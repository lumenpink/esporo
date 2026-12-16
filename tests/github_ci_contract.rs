//! Suite de contrato da CI no GitHub (ticket #22).
//! Le o `.github/workflows/ci.yml` da raiz do repo e afirma as
//! propriedades do espelho de checks da onda 1: guarda de
//! `github.server_url` nos dois jobs, imagem do GHCR, passo de
//! `safe.directory` apos o checkout e os mesmos comandos do
//! workflow canonico. Afirma tambem que o canonico
//! (`.forgejo/workflows/ci.yml`) segue intacto, com a imagem de
//! casa e sem a guarda do espelho. O contrato permanente mora em
//! `docs/dev/ci-e-espelho-github.md`; a prova viva (run verde no
//! Actions) fica no laudo de fechamento do ticket.

use std::path::PathBuf;

fn read_root(name: &str) -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(name);
    std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("{name} ilegivel na raiz do repo: {e}"))
}

fn github_ci() -> String {
    read_root(".github/workflows/ci.yml")
}

fn forgejo_ci() -> String {
    read_root(".forgejo/workflows/ci.yml")
}

fn count(haystack: &str, needle: &str) -> usize {
    haystack.matches(needle).count()
}

#[test]
fn espelho_existe_e_tem_os_dois_jobs_do_canonico() {
    let gh = github_ci();
    assert!(
        gh.contains("conformidade:"),
        "job de conformidade obrigatorio no espelho"
    );
    assert!(
        gh.contains("codigo:"),
        "job de codigo obrigatorio no espelho"
    );
    assert!(
        gh.contains("cccp check --strict"),
        "conformidade do espelho roda cccp check --strict"
    );
    assert!(
        gh.contains("cargo clippy --all-targets"),
        "codigo do espelho roda clippy"
    );
    assert!(
        gh.contains("cargo test"),
        "codigo do espelho roda os testes"
    );
}

#[test]
fn guarda_de_server_url_nos_dois_jobs() {
    let gh = github_ci();
    let guardas = count(&gh, "if: github.server_url == 'https://github.com'");
    assert!(
        guardas >= 2,
        "guarda de server_url obrigatoria nos dois jobs, achei {guardas}"
    );
}

#[test]
fn imagem_vem_do_ghcr_e_nao_da_gambi() {
    let gh = github_ci();
    let imagens = count(&gh, "image: ghcr.io/lumenpink/gost-ci-rust:latest");
    assert!(
        imagens >= 2,
        "os dois jobs usam a imagem do GHCR, achei {imagens}"
    );
    assert!(
        !gh.contains("gambi.2lp.in/lumen/gost-ci-rust"),
        "espelho nao pode apontar pra imagem de casa"
    );
}

#[test]
fn safe_directory_logo_apos_o_checkout_nos_dois_jobs() {
    let gh = github_ci();
    let passos = count(
        &gh,
        "git config --global --add safe.directory \"$GITHUB_WORKSPACE\"",
    );
    assert!(
        passos >= 2,
        "passo de safe.directory obrigatorio nos dois jobs, achei {passos}"
    );
}

#[test]
fn env_sem_chave_duplicada_sem_distinguir_caixa() {
    // Armadilha achada na prova do #22: o compilador de workflows do
    // GitHub trata chaves de `env` sem distinguir maiusculas de
    // minusculas e rejeita o arquivo inteiro se um par como
    // no_proxy/NO_PROXY aparecer junto no mesmo mapa. O canonico da
    // Forgejo aceita o par; o espelho fica so com a forma minuscula.
    let gh = github_ci();
    assert!(
        gh.contains("no_proxy:"),
        "espelho mantem o no_proxy em minusculas"
    );
    assert!(
        !gh.contains("NO_PROXY:"),
        "espelho nao pode trazer a chave NO_PROXY junto: o GitHub rejeita o par"
    );
}

#[test]
fn espelho_sem_publish_e_sem_segredo() {
    let gh = github_ci().to_lowercase();
    assert!(
        !gh.contains("publish") && !gh.contains("deploy"),
        "espelho e so de checks: nada de publish/deploy"
    );
    assert!(!gh.contains("secrets."), "espelho nao usa segredo nenhum");
}

#[test]
fn canonico_da_gambi_permanece_intacto() {
    let fj = forgejo_ci();
    assert!(
        fj.contains("gambi.2lp.in/lumen/gost-ci-rust:latest"),
        "canonico segue na imagem de casa"
    );
    assert!(
        !fj.contains("ghcr.io") && !fj.contains("github.server_url"),
        "canonico nao ganha imagem nem guarda do espelho"
    );
    assert!(
        fj.contains("conformidade:") && fj.contains("codigo:"),
        "canonico mantem os dois jobs"
    );
}
