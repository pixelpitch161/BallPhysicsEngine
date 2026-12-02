//! The pinned battles: a hash of every fighter once a second for three setups and two Lucks. Debug and release must
//! give the one file. When a change is meant to alter battles, run with `BLESS_GOLDEN=1`, then run again without it
//! in debug and with `--release`.

use bpe_army::{Battle, Setup, Side, setups};

#[test]
fn the_pinned_battles_keep_their_hashes() {
    let mut lines = String::from("# setup\tluck\tsecond\tblue\tred\thash\n");
    for name in ["example", "spears_riders", "archers_archers"] {
        for luck in [1, 2] {
            let mut b = Battle::new(&Setup { luck, ..setups::get(name) });
            for second in 1..=40 {
                b.run_to(second * 60);
                lines += &format!(
                    "{name}\t{luck}\t{second}\t{}\t{}\t{:016x}\n",
                    b.count(Side::Blue),
                    b.count(Side::Red),
                    b.hash()
                );
            }
        }
    }
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden-army.txt");
    if std::env::var_os("BLESS_GOLDEN").is_some() {
        std::fs::write(&path, &lines).unwrap();
        return;
    }
    // A Windows checkout made before .gitattributes kept these LF may still hold CRLF.
    let expected = std::fs::read_to_string(&path)
        .expect("the golden file is missing; run with BLESS_GOLDEN=1")
        .replace("\r\n", "\n");
    let differ: Vec<_> = expected
        .lines()
        .zip(lines.lines())
        .filter(|(a, b)| a != b)
        .map(|(a, b)| format!("  was  {a}\n  now  {b}"))
        .collect();
    assert!(
        differ.is_empty() && expected.lines().count() == lines.lines().count(),
        "battles changed:\n{}",
        differ.join("\n")
    );
}
