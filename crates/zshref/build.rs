//! Data-source auto-detect for the embedded lexicon.
//!
//! `src/lexicon.rs` embeds JSONs via `include_bytes!`, which takes a literal
//! path, so the source is picked at compile time here — from
//! `ZSHREF_DATA_SOURCE` or what exists on disk — and handed over as absolute
//! paths via `env!`: `ZSHREF_INDEX_JSON`, `ZSHREF_RECORDS_JSON`,
//! `ZSHREF_RESOLVER_FIXTURE`.
//!
//! `index.json.version` is checked here first, so a stale data source fails
//! the build on the version rather than on whichever field moved.
//!
//! Design: dev-docs/data-sync.md.

use std::{
    env, fs,
    path::{Path, PathBuf},
};

#[path = "src/index_version.rs"]
mod index_version;
use index_version::INDEX_VERSION;

/// Where one data source keeps the lexicon JSONs and the resolver fixture.
struct Source {
    name: &'static str,
    json_dir: PathBuf,
    fixture: PathBuf,
}

impl Source {
    fn index(&self) -> PathBuf {
        self.json_dir.join("index.json")
    }
    fn records(&self) -> PathBuf {
        self.json_dir.join("records.json")
    }
}

fn main() {
    let manifest: PathBuf = env::var_os("CARGO_MANIFEST_DIR")
        .expect("CARGO_MANIFEST_DIR unset")
        .into();

    let vendored = Source {
        name: "vendored",
        json_dir: manifest.join("data/json"),
        fixture: manifest.join("data/resolver-fixture.json"),
    };
    // The crate's place in the monorepo: `crates/zshref/`.
    let artifacts = manifest.join("../../packages/zsh-lexicon/artifacts");
    let monorepo = Source {
        name: "monorepo",
        json_dir: artifacts.join("json"),
        fixture: artifacts.join("resolver-fixture/resolver-fixture.json"),
    };

    // Re-detect on the override changing or a present
    // candidate vanishing (`make vendor-clean`). A missing path
    // would re-run this script — and rebuild the crate — on every build, so
    // an appearing candidate is only seen through the override. The
    // embedded files themselves are tracked by rustc's dep-info.
    println!("cargo:rerun-if-env-changed=ZSHREF_DATA_SOURCE");
    for path in [vendored.index(), monorepo.index()]
        .iter()
        .filter(|p| p.exists())
    {
        println!("cargo:rerun-if-changed={}", path.display());
    }
    let source = data_source(&manifest, &vendored, &monorepo);
    check_version(source);
    println!(
        "cargo:rustc-env=ZSHREF_INDEX_JSON={}",
        source.index().display()
    );
    println!(
        "cargo:rustc-env=ZSHREF_RECORDS_JSON={}",
        source.records().display()
    );
    println!(
        "cargo:rustc-env=ZSHREF_RESOLVER_FIXTURE={}",
        source.fixture.display()
    );
}

fn data_source<'s>(manifest: &Path, vendored: &'s Source, monorepo: &'s Source) -> &'s Source {
    match env::var("ZSHREF_DATA_SOURCE") {
        Ok(s) if s == vendored.name => {
            if vendored.index().exists() {
                vendored
            } else {
                panic_with_help(manifest, vendored, monorepo)
            }
        }
        Ok(s) if s == monorepo.name => {
            if monorepo.index().exists() {
                monorepo
            } else {
                panic_with_help(manifest, vendored, monorepo)
            }
        }
        Ok(s) => panic!("ZSHREF_DATA_SOURCE must be vendored or monorepo, got {s:?}"),
        // Monorepo first: always fresh, unlike a possibly stale `data/`.
        // Absent in a published `.crate`, which falls through to vendored.
        Err(_) if monorepo.index().exists() => monorepo,
        Err(_) if vendored.index().exists() => vendored,
        Err(_) => panic_with_help(manifest, vendored, monorepo),
    }
}

fn check_version(source: &Source) {
    #[derive(serde::Deserialize)]
    struct Versioned {
        version: u32,
    }
    let index = source.index();
    let bytes = fs::read(&index).unwrap_or_else(|e| panic!("read {}: {e}", index.display()));
    let Versioned { version } =
        serde_json::from_slice(&bytes).unwrap_or_else(|e| panic!("parse {}: {e}", index.display()));
    assert_eq!(
        version,
        INDEX_VERSION,
        "{} is version {version}; this crate reads version {INDEX_VERSION} — stale {} data, or a crate behind the format (dev-docs/data-sync.md)",
        index.display(),
        source.name
    );
}

fn panic_with_help(manifest: &Path, vendored: &Source, monorepo: &Source) -> ! {
    panic!(
        "\nzshref: no data source found. Expected one of:\n\
           - {vendored} (vendored mode; run `make vendor` from the repo root)\n\
           - {monorepo} (monorepo mode; run `make cli` from the repo root)\n\
         \n\
         See {design} for the full design.\n",
        design = manifest.join("dev-docs/data-sync.md").display(),
        vendored = vendored.json_dir.display(),
        monorepo = monorepo.json_dir.display(),
    );
}
