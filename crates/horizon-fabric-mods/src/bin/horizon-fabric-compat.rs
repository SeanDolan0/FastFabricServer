//! CLI tool reporting Fabric mod server compatibility against a façade class directory
//! and optional extra library JARs (including recursive Jar-in-Jar modules).

#![forbid(unsafe_code)]

use std::collections::BTreeSet;
use std::env;
use std::fs;
use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use horizon_fabric_mods::metadata::FabricModMetadata;
use horizon_fabric_mods::report::{ModCompatReport, analyze_jar_bytes, format_markdown};
use zip::ZipArchive;

const MAX_NESTING_DEPTH: usize = 4;
const MAX_NESTED_JAR_BYTES: usize = 32 * 1024 * 1024;
const MAX_META_BYTES: usize = 1024 * 1024;

#[derive(Debug, Default, PartialEq, Eq)]
struct CliArgs {
    jars: Vec<PathBuf>,
    mods_dirs: Vec<PathBuf>,
    facade_dirs: Vec<PathBuf>,
    extra_jars: Vec<PathBuf>,
    available_classes: BTreeSet<String>,
    include_nested: bool,
    json: bool,
    help: bool,
}

fn parse_args<I: IntoIterator<Item = String>>(args: I) -> Result<CliArgs, String> {
    let mut out = CliArgs {
        include_nested: true,
        ..CliArgs::default()
    };
    let mut it = args.into_iter();
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "-h" | "--help" => {
                out.help = true;
                return Ok(out);
            }
            "--jar" => out.jars.push(PathBuf::from(next_val(&mut it, "--jar")?)),
            "--mods-dir" => out
                .mods_dirs
                .push(PathBuf::from(next_val(&mut it, "--mods-dir")?)),
            "--facade-dir" => out
                .facade_dirs
                .push(PathBuf::from(next_val(&mut it, "--facade-dir")?)),
            "--extra-jar" => out
                .extra_jars
                .push(PathBuf::from(next_val(&mut it, "--extra-jar")?)),
            "--available-class" => {
                let raw = next_val(&mut it, "--available-class")?;
                out.available_classes.insert(raw.replace('.', "/"));
            }
            "--no-nested" => out.include_nested = false,
            "--include-nested" => out.include_nested = true,
            "--markdown" => out.json = false,
            "--json" => out.json = true,
            other => return Err(format!("unknown argument `{other}` (use --help)")),
        }
    }
    if out.jars.is_empty() && out.mods_dirs.is_empty() {
        return Err("provide at least one --jar <path> or --mods-dir <dir>".to_owned());
    }
    Ok(out)
}

fn next_val<I: Iterator<Item = String>>(it: &mut I, flag: &str) -> Result<String, String> {
    it.next()
        .ok_or_else(|| format!("missing value after `{flag}`"))
}

fn print_usage() {
    eprintln!(
        "Usage: horizon-fabric-compat [OPTIONS]\n\
         \n\
         Options:\n\
         \x20 --jar <path>             Analyze a mod JAR (repeatable)\n\
         \x20 --mods-dir <dir>         Analyze all .jar files in a directory (repeatable)\n\
         \x20 --facade-dir <dir>       Collect .java/.class façade names recursively (repeatable)\n\
         \x20 --extra-jar <path>       Collect .class names from a library JAR (repeatable)\n\
         \x20 --available-class <name> Add a class name (`.` or `/` form, repeatable)\n\
         \x20 --no-nested              Skip recursive Jar-in-Jar analysis\n\
         \x20 --markdown               Emit Markdown summary table (default)\n\
         \x20 --json                   Emit pretty JSON report array\n\
         \x20 -h, --help               Show this help"
    );
}

fn collect_facade_dir(root: &Path, dir: &Path, out: &mut BTreeSet<String>) -> Result<(), String> {
    let entries =
        fs::read_dir(dir).map_err(|e| format!("failed reading `{}`: {e}", dir.display()))?;
    let mut paths = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|e| format!("failed reading `{}`: {e}", dir.display()))?;
        paths.push(entry.path());
    }
    paths.sort();
    for path in paths {
        let meta =
            fs::metadata(&path).map_err(|e| format!("failed stating `{}`: {e}", path.display()))?;
        if meta.is_dir() {
            collect_facade_dir(root, &path, out)?;
        } else if let Ok(rel) = path.strip_prefix(root) {
            let rel_str = rel.to_string_lossy().replace('\\', "/");
            if let Some(cls) = rel_str
                .strip_suffix(".java")
                .or_else(|| rel_str.strip_suffix(".class"))
            {
                out.insert(cls.to_owned());
            }
        }
    }
    Ok(())
}

fn collect_jar_classes(path: &Path, out: &mut BTreeSet<String>) -> Result<(), String> {
    let bytes = fs::read(path).map_err(|e| format!("failed reading `{}`: {e}", path.display()))?;
    let mut archive = ZipArchive::new(Cursor::new(&bytes))
        .map_err(|e| format!("corrupt JAR `{}`: {e}", path.display()))?;
    for i in 0..archive.len() {
        let entry = archive
            .by_index(i)
            .map_err(|e| format!("failed reading entry {i} in `{}`: {e}", path.display()))?;
        let name = entry
            .name()
            .map_err(|e| format!("invalid entry name {i} in `{}`: {e}", path.display()))?
            .into_owned();
        if let Some(cls) = name.strip_suffix(".class") {
            out.insert(cls.to_owned());
        }
    }
    Ok(())
}

fn collect_mod_jars(dir: &Path) -> Result<Vec<PathBuf>, String> {
    let entries =
        fs::read_dir(dir).map_err(|e| format!("failed reading `{}`: {e}", dir.display()))?;
    let mut jars = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|e| format!("failed reading `{}`: {e}", dir.display()))?;
        let path = entry.path();
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default();
        if name.starts_with('.') || !name.ends_with(".jar") {
            continue;
        }
        if fs::metadata(&path).is_ok_and(|m| m.is_file()) {
            jars.push(path);
        }
    }
    jars.sort();
    Ok(jars)
}

fn analyze_with_nested(
    source: &str,
    bytes: &[u8],
    available: &BTreeSet<String>,
    include_nested: bool,
    depth: usize,
    out: &mut Vec<ModCompatReport>,
) {
    out.push(analyze_jar_bytes(source, bytes, available));
    if !include_nested || depth >= MAX_NESTING_DEPTH {
        return;
    }
    let Ok(mut archive) = ZipArchive::new(Cursor::new(bytes)) else {
        return;
    };
    let Ok(meta_bytes) = read_entry_bounded(&mut archive, "fabric.mod.json", MAX_META_BYTES) else {
        return;
    };
    let Ok(meta) = FabricModMetadata::parse_bytes(&meta_bytes) else {
        return;
    };
    for jar_ref in meta.jars {
        if !is_safe_nested_path(&jar_ref.file) {
            continue;
        }
        if let Ok(child_bytes) =
            read_entry_bounded(&mut archive, &jar_ref.file, MAX_NESTED_JAR_BYTES)
        {
            let child_source = format!("{source}!/{}", jar_ref.file);
            analyze_with_nested(&child_source, &child_bytes, available, true, depth + 1, out);
        }
    }
}

fn is_safe_nested_path(path: &str) -> bool {
    !path.is_empty()
        && !path.starts_with('/')
        && !path.contains('\\')
        && !path.contains('\0')
        && !path
            .split('/')
            .any(|s| s.is_empty() || s == "." || s == "..")
}

fn read_entry_bounded<R: Read + std::io::Seek>(
    archive: &mut ZipArchive<R>,
    name: &str,
    max_bytes: usize,
) -> Result<Vec<u8>, ()> {
    let entry = archive.by_name(name).map_err(|_| ())?;
    if entry.size() > max_bytes as u64 {
        return Err(());
    }
    let mut buf = Vec::new();
    entry
        .take(max_bytes.saturating_add(1) as u64)
        .read_to_end(&mut buf)
        .map_err(|_| ())?;
    if buf.len() > max_bytes {
        return Err(());
    }
    Ok(buf)
}

fn run(args: CliArgs) -> Result<String, String> {
    let mut available = args.available_classes;
    for dir in &args.facade_dirs {
        collect_facade_dir(dir, dir, &mut available)?;
    }
    for jar in &args.extra_jars {
        collect_jar_classes(jar, &mut available)?;
    }

    let mut targets = args.jars;
    for dir in &args.mods_dirs {
        targets.extend(collect_mod_jars(dir)?);
    }

    let mut reports = Vec::new();
    for jar in &targets {
        let source = jar.display().to_string();
        let bytes =
            fs::read(jar).map_err(|e| format!("failed reading `{}`: {e}", jar.display()))?;
        analyze_with_nested(
            &source,
            &bytes,
            &available,
            args.include_nested,
            0,
            &mut reports,
        );
    }

    if args.json {
        serde_json::to_string_pretty(&reports).map_err(|e| format!("JSON encode error: {e}"))
    } else {
        Ok(format_markdown(&reports))
    }
}

fn main() -> ExitCode {
    let args = match parse_args(env::args().skip(1)) {
        Ok(a) => a,
        Err(e) => {
            eprintln!("error: {e}");
            print_usage();
            return ExitCode::from(2);
        }
    };
    if args.help {
        print_usage();
        return ExitCode::SUCCESS;
    }
    match run(args) {
        Ok(output) => {
            print!("{output}");
            if !output.ends_with('\n') {
                println!();
            }
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use zip::ZipWriter;
    use zip::write::SimpleFileOptions;

    fn make_jar(entries: &[(&str, &[u8])]) -> Vec<u8> {
        let mut buf = Vec::new();
        {
            let mut zw = ZipWriter::new(Cursor::new(&mut buf));
            let opts = SimpleFileOptions::default();
            for (name, data) in entries {
                zw.start_file(*name, opts).unwrap();
                zw.write_all(data).unwrap();
            }
            zw.finish().unwrap();
        }
        buf
    }

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "horizon-fabric-compat-{tag}-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn parses_cli_flags_and_normalizes_available_classes() {
        let args = parse_args(
            [
                "--jar",
                "a.jar",
                "--facade-dir",
                "facade",
                "--extra-jar",
                "lib.jar",
                "--available-class",
                "com.mojang.brigadier.CommandDispatcher",
                "--json",
                "--no-nested",
            ]
            .into_iter()
            .map(str::to_owned),
        )
        .unwrap();
        assert_eq!(args.jars, vec![PathBuf::from("a.jar")]);
        assert_eq!(args.facade_dirs, vec![PathBuf::from("facade")]);
        assert_eq!(args.extra_jars, vec![PathBuf::from("lib.jar")]);
        assert!(
            args.available_classes
                .contains("com/mojang/brigadier/CommandDispatcher")
        );
        assert!(args.json);
        assert!(!args.include_nested);
        assert!(parse_args(Vec::<String>::new()).is_err());
    }

    #[test]
    fn end_to_end_facade_dir_extra_jar_and_nested_jij_outputs() {
        let dir = temp_dir("e2e");
        let facade = dir.join("facade/net/minecraft/server");
        fs::create_dir_all(&facade).unwrap();
        fs::write(
            facade.join("MinecraftServer.java"),
            "class MinecraftServer {}",
        )
        .unwrap();

        let extra_jar = dir.join("extra.jar");
        fs::write(
            &extra_jar,
            make_jar(&[("com/mojang/brigadier/CommandDispatcher.class", b"")]),
        )
        .unwrap();

        let nested = make_jar(&[(
            "fabric.mod.json",
            br#"{"schemaVersion":1,"id":"nested_lib","version":"2.0.0"}"#,
        )]);
        let root = make_jar(&[
            (
                "fabric.mod.json",
                br#"{"schemaVersion":1,"id":"root_mod","version":"1.0.0","jars":[{"file":"META-INF/jars/nested.jar"}]}"#,
            ),
            ("META-INF/jars/nested.jar", &nested),
        ]);
        let root_jar = dir.join("root.jar");
        fs::write(&root_jar, root).unwrap();

        let md = run(CliArgs {
            jars: vec![root_jar.clone()],
            facade_dirs: vec![dir.join("facade")],
            extra_jars: vec![extra_jar],
            include_nested: true,
            ..CliArgs::default()
        })
        .unwrap();
        assert!(md.contains("| `root_mod` | `1.0.0` | Fabric | 0 | 0 | Supported |"));
        assert!(md.contains("| `nested_lib` | `2.0.0` | Fabric | 0 | 0 | Supported |"));

        let json_out = run(CliArgs {
            jars: vec![root_jar],
            include_nested: false,
            json: true,
            ..CliArgs::default()
        })
        .unwrap();
        let parsed: Vec<ModCompatReport> = serde_json::from_str(&json_out).unwrap();
        assert_eq!(parsed.len(), 1);
        assert_eq!(parsed[0].mod_id.as_deref(), Some("root_mod"));

        let _ = fs::remove_dir_all(&dir);
    }
}
