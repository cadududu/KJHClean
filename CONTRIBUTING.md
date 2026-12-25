# Mudando o KJH Clean

**Ideias e problemas são bem-vindos nas [issues](https://github.com/cadududu/KJHClean/issues).** Os *pull requests* estão abertos só para
colaboradores: as atualizações chegam sozinhas ao computador de quem usa, então o código que entra aqui passa por poucas mãos. Você pode fazer a
sua própria cópia e mudar o que quiser, dentro da licença.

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
- Os textos passam por `tr("…")`: a chave é o inglês e as traduções ficam em `crates/core/src/` (`pt.txt`, `es.txt`, `fr.txt`,
  `ja.txt`, `zh-hans.txt` e `zh-hant.txt`), uma por linha, com as mesmas chaves na mesma ordem. Um teste confere.
- Dependências novas precisam de um bom motivo.

Ao relatar um problema, diga a versão do Windows (`winver`), quantas telas usa e se acontece também com `--try`. Se o programa fechou
sozinho, junte `%LOCALAPPDATA%\KJH Clean\crash.txt`, depois de conferir se não há nada pessoal nele.

`motion`, `shapes` e `compose` são MIT ou Apache-2.0; o resto é GPL-3.0.
