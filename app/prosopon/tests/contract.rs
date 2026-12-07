//! `web/src/wire/generated/prosopon.ts` is declared here, once.

#[test]
fn generates_the_frameworks_contract_types() {
    let out = prosopon::contract::typescript();
    assert!(out.contains("export type Effect<A, X>"), "{out}");
    assert!(
        out.contains("export type Input<C, H, A, S = Never>"),
        "{out}"
    );
    if let Ok(dir) = std::env::var("TS_RS_EXPORT_DIR") {
        std::fs::create_dir_all(&dir).expect("the export directory is writable");
        std::fs::write(std::path::Path::new(&dir).join("prosopon.ts"), out)
            .expect("prosopon.ts is writable");
    }
}
