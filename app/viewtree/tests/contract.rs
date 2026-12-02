//! `web/src/wire/generated/viewtree.ts` is declared here, once.

#![cfg(feature = "host")]

#[test]
fn generates_the_hosts_contract_types() {
    let out = viewtree::contract::typescript();
    assert!(out.contains("export type SubPatch<K, V>"), "{out}");
    assert!(out.contains("export const OP"), "{out}");
    if let Ok(dir) = std::env::var("TS_RS_EXPORT_DIR") {
        std::fs::create_dir_all(&dir).expect("the export directory is writable");
        std::fs::write(std::path::Path::new(&dir).join("viewtree.ts"), out)
            .expect("viewtree.ts is writable");
    }
}
