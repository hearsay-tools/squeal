# json-probe (throwaway)

Spec 032 research, `toolchain-and-platform` Q6: where `serde_json`'s output differs from
`JSON.stringify`. Build output goes to `$TMPDIR`. Run:

    cargo run -q --release -j 2 --target-dir "$TMPDIR/sq032-json-probe" > rust.txt
    node compare.mjs > js.txt && diff rust.txt js.txt
