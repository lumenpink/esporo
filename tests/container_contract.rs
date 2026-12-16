//! Suite de contrato do conteiner (ticket #21).
//! Le o `Dockerfile` (e o `.dockerignore`) da raiz do repo e afirma
//! as propriedades que o aceite do ticket exige: multi-stage,
//! binario em release, processo nao-root, porta e healthcheck.
//! A prova viva da imagem (build e boot do conteiner) mora na
//! implantacao (tulipa-infra#140); aqui o contrato e estatico.

use std::path::PathBuf;

fn read_root(name: &str) -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(name);
    std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("{name} ilegivel na raiz do repo: {e}"))
}

fn dockerfile() -> String {
    read_root("Dockerfile")
}

fn from_lines(df: &str) -> Vec<&str> {
    df.lines()
        .map(str::trim)
        .filter(|l| l.to_uppercase().starts_with("FROM "))
        .collect()
}

#[test]
fn dockerfile_e_multi_stage_com_runtime_slim() {
    let df = dockerfile();
    let froms = from_lines(&df);
    assert!(
        froms.len() >= 2,
        "esperado builder + runtime, achei {} estagios",
        froms.len()
    );
    let runtime = froms.last().unwrap().to_lowercase();
    assert!(
        runtime.contains("debian") && runtime.contains("slim"),
        "runtime deve ser debian slim, achei: {runtime}"
    );
}

#[test]
fn builder_compila_o_binario_em_release() {
    let df = dockerfile();
    assert!(
        df.contains("cargo build --release"),
        "builder precisa compilar em release"
    );
    assert!(
        df.contains("target/release/esporo"),
        "runtime precisa receber o binario esporo do builder"
    );
}

#[test]
fn processo_roda_como_nao_root() {
    let df = dockerfile();
    let user_lines: Vec<&str> = df
        .lines()
        .map(str::trim)
        .filter(|l| l.to_uppercase().starts_with("USER "))
        .collect();
    assert_eq!(user_lines.len(), 1, "um unico USER, no runtime");
    let user = user_lines[0].to_lowercase();
    assert!(
        user.contains("1000"),
        "USER deve ser o uid dedicado 1000, achei: {user}"
    );
    assert!(
        !user.contains("root") && !user.ends_with(" 0") && !user.ends_with(":0"),
        "USER nao pode ser root: {user}"
    );
}

#[test]
fn expoe_8471_e_healthcheck_consulta_healthz() {
    let df = dockerfile();
    assert!(df.contains("EXPOSE 8471"), "EXPOSE 8471 obrigatorio");
    assert!(df.contains("HEALTHCHECK"), "HEALTHCHECK obrigatorio");
    assert!(
        df.contains("127.0.0.1:8471/healthz"),
        "healthcheck deve consultar o /healthz local na 8471"
    );
}

#[test]
fn entrypoint_e_o_binario_esporo() {
    let df = dockerfile();
    let entry: Vec<&str> = df
        .lines()
        .map(str::trim)
        .filter(|l| l.to_uppercase().starts_with("ENTRYPOINT"))
        .collect();
    assert_eq!(entry.len(), 1);
    assert!(
        entry[0].contains("esporo"),
        "ENTRYPOINT deve ser o binario esporo, achei: {}",
        entry[0]
    );
}

#[test]
fn sem_latest_e_sem_segredo_na_imagem() {
    let df = dockerfile();
    for from in from_lines(&df) {
        assert!(
            !from.to_lowercase().contains(":latest"),
            "FROM sem :latest: {from}"
        );
    }
    let lower = df.to_lowercase();
    assert!(
        !lower.contains("password") && !lower.contains("api_key"),
        "nenhum segredo pode entrar na imagem"
    );
}

#[test]
fn dockerignore_cobre_target_e_git() {
    let di = read_root(".dockerignore");
    assert!(
        di.lines().any(|l| l.trim().starts_with("target")),
        ".dockerignore precisa cobrir target/"
    );
    assert!(
        di.lines().any(|l| l.trim().starts_with(".git")),
        ".dockerignore precisa cobrir .git"
    );
}
