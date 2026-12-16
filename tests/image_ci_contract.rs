//! Suite de contrato do pipeline da imagem (ticket #26).
//! Le o `.github/workflows/image.yml` da raiz do repo e afirma as
//! propriedades do desenho registrado em `docs/dev/conteiner.md`:
//! workflow dedicado so no GitHub (guarda de `github.server_url`),
//! publicacao no GHCR com o GITHUB_TOKEN (`packages: write`),
//! build em PR sem publicar, publish em push na main, tag
//! `<VERSAO>-<sha-curto>` derivada do arquivo `VERSION` e do
//! commit, e ausencia total de `:latest`. Afirma tambem que o
//! canonico da Forgejo segue sem job de imagem e que o espelho
//! de checks nao ganhou publicacao. A prova viva (run verde no
//! Actions + pull anonimo da tag) fica no laudo do ticket.

use std::path::PathBuf;

fn read_root(name: &str) -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(name);
    std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("{name} ilegivel na raiz do repo: {e}"))
}

fn image_ci() -> String {
    read_root(".github/workflows/image.yml")
}

#[test]
fn workflow_da_imagem_existe_com_guarda_e_permissoes() {
    let wf = image_ci();
    assert!(
        wf.contains("if: github.server_url == 'https://github.com'"),
        "job da imagem exige a guarda de github.server_url"
    );
    assert!(
        wf.contains("packages: write"),
        "publicar no GHCR exige packages: write"
    );
    assert!(
        wf.contains("contents: read"),
        "permissions explicitas incluem contents: read"
    );
}

#[test]
fn publica_com_github_token_sem_segredo_pessoal() {
    let wf = image_ci();
    assert!(
        wf.contains("docker/login-action"),
        "login no GHCR via docker/login-action"
    );
    assert!(
        wf.contains("secrets.GITHUB_TOKEN"),
        "login usa o GITHUB_TOKEN do proprio Actions"
    );
    assert!(
        wf.contains("ghcr.io"),
        "destino da imagem e o GHCR"
    );
}

#[test]
fn gatilhos_pr_constroi_sem_publicar_e_push_publica() {
    let wf = image_ci();
    assert!(
        wf.contains("pull_request:"),
        "PR dispara o build como check"
    );
    assert!(
        wf.contains("push:"),
        "push na main dispara build e publish"
    );
    assert!(
        wf.contains("docker/build-push-action"),
        "build via docker/build-push-action"
    );
    assert!(
        wf.contains("docker/setup-buildx-action"),
        "buildx configurado via docker/setup-buildx-action"
    );
    assert!(
        wf.contains("github.event_name == 'push'") || wf.contains("github.event_name != 'pull_request'"),
        "o push da imagem e condicional ao evento (PR nao publica)"
    );
}

#[test]
fn tag_rastreavel_versao_mais_sha_e_sem_latest() {
    let wf = image_ci();
    assert!(
        wf.contains("ghcr.io/lumenpink/esporo:"),
        "imagem publicada como ghcr.io/lumenpink/esporo"
    );
    assert!(
        wf.contains("VERSION"),
        "a tag deriva da versao do arquivo VERSION (cccp)"
    );
    assert!(
        wf.contains("cut -c1-7") || wf.contains("::7"),
        "a tag inclui o sha curto do commit"
    );
    assert!(
        !wf.contains(":latest"),
        "proibido :latest em qualquer ponto do workflow (GOST)"
    );
}

#[test]
fn sem_a_armadilha_do_par_de_proxy_do_ticket_22() {
    let wf = image_ci();
    assert!(
        !(wf.contains("no_proxy") && wf.contains("NO_PROXY")),
        "no_proxy e NO_PROXY juntos no mesmo arquivo rejeitam o workflow no GitHub"
    );
}

#[test]
fn canonico_e_espelho_de_checks_sem_publicacao() {
    let forgejo = read_root(".forgejo/workflows/ci.yml");
    assert!(
        !forgejo.contains("build-push-action") && !forgejo.contains("lumenpink/esporo"),
        "o canonico da Forgejo segue sem job de imagem"
    );
    let checks = read_root(".github/workflows/ci.yml");
    assert!(
        !checks.contains("build-push-action") && !checks.contains("packages: write"),
        "o espelho de checks continua so checks, sem publicacao"
    );
}
