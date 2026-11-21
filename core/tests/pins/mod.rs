//! Holding builds to numbers pinned in a test, shared by the files that
//! pin them (`pinned.rs`, `pinned_furniture.rs`).
//!
//! A pinned list is checked whole, so that a change meant to move some of
//! its numbers is pinned anew from one run: the failure names each entry
//! that changed and prints the whole list as it now is, to paste over the
//! old. (Each file had a test marked ignore that printed the lists, to
//! be run by hand; the user asked on 2026-11-21 that no test be left out,
//! and the check's own failure says the same.)

/// What changed between `got` and `want`, a pinned list called `name`
/// whose entries are named by `labels`: nothing if they are the same, and
/// otherwise the entries that changed and `got` as a constant to paste.
pub fn changed(name: &str, labels: &[String], got: &[(usize, u64)], want: &[(usize, u64)]) -> String {
    if got == want {
        return String::new();
    }
    let moved: Vec<String> = labels.iter().zip(got.iter().zip(want)).filter(|(_, (g, w))| g != w).map(|(label, (g, w))| format!("{label}: {w:?} is now {g:?}")).collect();
    format!("{name}: {} of the {} pinned changed ({}); as it now is:\nconst {name}: [(usize, u64); {}] = {got:?};\n", moved.len(), want.len(), moved.join("; "), got.len())
}
