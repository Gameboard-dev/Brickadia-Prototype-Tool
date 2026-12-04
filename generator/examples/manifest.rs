//! Writes the generator's built-in list of files (`generator/manifest.txt`,
//! see `brickloft_generator::manifest`) from the archives and files it is
//! given: each download's size and SHA-256, and each file it installs.
//! The release workflow runs it on the DLL packs it has just built, before
//! it builds the generator, so the program checks exactly those files; it
//! was run here on stable-diffusion.cpp's own release for the list in the
//! repository.
//!
//!   cargo run -p brickloft-generator --example manifest -- OUT ITEM...
//!
//! The items, in order:
//!
//!   --pack NAME              start a pack
//!   --zip PATH URL INTO      an archive downloaded from URL; its members
//!                            installed in the folder INTO, except programs
//!                            and scripts (.exe, .bat, .sh), which the
//!                            generator does not use
//!   --file PATH URL INTO     a file downloaded from URL into INTO
//!   --keep NAME FROM         pack NAME as the list FROM has it (the model's
//!                            weights, whose hashes are pinned, not rebuilt)

use brickloft_generator::manifest::{Entry, Get, Manifest, Pack};
use sha2::{Digest, Sha256};
use std::io::Read;

fn sha256(mut r: impl Read) -> ([u8; 32], u64) {
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 1 << 20];
    let mut n = 0u64;
    loop {
        let k = r.read(&mut buf).expect("reading");
        if k == 0 {
            return (h.finalize().into(), n);
        }
        h.update(&buf[..k]);
        n += k as u64;
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let out = args.first().expect("OUT ITEM...").clone();
    let mut m = Manifest { packs: Vec::new() };
    let mut i = 1;
    let arg = |i: usize| args.get(i).cloned().unwrap_or_else(|| panic!("an argument after {}", args[i - 1]));
    while i < args.len() {
        match args[i].as_str() {
            "--pack" => {
                m.packs.push(Pack { name: arg(i + 1), gets: Vec::new() });
                i += 2;
            }
            "--zip" | "--file" => {
                let (path, url, into) = (arg(i + 1), arg(i + 2), arg(i + 3));
                let into = into.trim_end_matches('/');
                let (sha, size) = sha256(std::fs::File::open(&path).unwrap_or_else(|e| panic!("{path}: {e}")));
                let mut files = Vec::new();
                if args[i] == "--zip" {
                    let mut f = std::fs::File::open(&path).unwrap();
                    let mut members = brickloft_generator::zip::members(&mut f).unwrap_or_else(|e| panic!("{path}: {e}"));
                    members.sort_by(|a, b| a.name.cmp(&b.name));
                    for member in members.iter().filter(|m| !m.name.ends_with('/') && ![".exe", ".bat", ".sh"].iter().any(|x| m.name.to_ascii_lowercase().ends_with(x))) {
                        assert!(!member.name.contains('/'), "{path}: {} is in a folder; the packs are flat", member.name);
                        let mut bytes = Vec::new();
                        brickloft_generator::zip::unpack(&mut f, member, &mut bytes).unwrap_or_else(|e| panic!("{path} {}: {e}", member.name));
                        let (sha, size) = sha256(bytes.as_slice());
                        files.push(Entry { path: format!("{into}/{}", member.name), size, sha256: sha });
                    }
                } else {
                    let name = url.rsplit('/').next().unwrap();
                    files.push(Entry { path: format!("{into}/{name}"), size, sha256: sha });
                }
                m.packs.last_mut().expect("--pack before a download").gets.push(Get { url, size, sha256: sha, files });
                i += 4;
            }
            "--keep" => {
                let (name, from) = (arg(i + 1), arg(i + 2));
                let kept = Manifest::parse(&std::fs::read_to_string(&from).unwrap()).unwrap();
                m.packs.push(kept.pack(&name).unwrap_or_else(|| panic!("{from} has no pack {name}")).clone());
                i += 3;
            }
            other => panic!("unknown item {other}: --pack, --zip, --file or --keep"),
        }
    }
    let head = "# The generator's built-in list of the files it downloads, installs and loads, each with its size and\n# SHA-256 (generator/src/manifest.rs). Written by `cargo run -p brickloft-generator --example manifest`;\n# the release workflow writes it again from the DLLs it builds.\n";
    let text = format!("{head}{}", m.text());
    Manifest::parse(&text).expect("the list written reads back");
    std::fs::write(&out, text.replace('\n', "\r\n")).unwrap();
    println!("wrote {out}: {} packs, {} files", m.packs.len(), m.packs.iter().map(|p| p.files().count()).sum::<usize>());
}
