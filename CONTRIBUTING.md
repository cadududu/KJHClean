# Mudando o KJH Clean

```
cargo build -p smooth-shell --profile fast        compila em segundos
target\fast\kjh-clean.exe --try                   abre ao lado da barra do Windows
```

Antes de enviar uma mudança:

```
cargo fmt --all
cargo clippy --workspace --all-targets
cargo test --workspace
cargo audit
cargo deny check
```

- A lógica fica em `core`, com teste.
- Uma mudança visual vem com imagem: `kjh-clean --render home out.png`, no tema escuro e no claro (`light`).
- Nada pode rodar quando nada acontece.
- O que mexe com a barra do Windows precisa sobreviver a um `taskkill /F` a qualquer momento.
- Os textos passam por `tr("…")`: a chave é o inglês e a tradução fica em `crates/core/src/pt.txt`, uma por linha.
- Dependências novas precisam de um bom motivo.

Ao relatar um problema, diga a versão do Windows (`winver`), quantas telas usa e se acontece também com `--try`. Se o programa fechou
sozinho, junte `%LOCALAPPDATA%\KJH Clean\crash.txt`, depois de conferir se não há nada pessoal nele.

`motion`, `shapes` e `compose` são MIT ou Apache-2.0; o resto é GPL-3.0.
