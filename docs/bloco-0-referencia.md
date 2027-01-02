# Bloco 0: referência, testes e quadro de defeitos

Feito em 2 de janeiro de 2027. A barra não mudou: só entraram testes, uma ferramenta de medição e este registro.

- **Referência:** v0.5.95, commit `efbb9f7`. A `main`, a tag e o ponto de partida deste trabalho são o mesmo commit, sem diferenças.
- **Ambiente:** Windows Server 2025 (26100) descartável do GitHub, tela de 1024x768 a 100%, 4 processadores, sem placa de vídeo. Perfil temporário e janelas fictícias.
- **Testes do projeto:** 371 passaram, nenhum falhou e 4 são ignorados de propósito ([execução 1](https://github.com/cadududu/KJHClean/actions/runs/53277197864)).
- **Alt+Tab com teclas de verdade:** [execução 1](https://github.com/cadududu/KJHClean/actions/runs/53277197864) e [execução 2](https://github.com/cadududu/KJHClean/actions/runs/53279548480), a segunda comparada com o Alt+Tab do próprio Windows. Na primeira, o terminal do GitHub contava como janela e o mouse influenciou alguns casos. Valem os números da segunda.
- **Ferramenta:** `.github/medir-alternador.ps1`. Só anota "igual" ou "DIFERENTE", sem aprovar nem reprovar, e se recusa a rodar fora do GitHub.

## O caminho do Alt+Tab

1. `platform/src/keys.rs`: um gancho de teclado vê Alt+Tab, guarda a tecla e avisa a barra (`Switch`, `SwitchKey`, `SwitchDone`).
2. `shell/src/input.rs`: no primeiro Tab, tira uma lista das janelas e escolhe a segunda. A grade só aparece depois de 90 ms.
3. `shell/src/views/switcher.rs`: calcula a grade e as páginas. `compose/src/thumbs.rs` pede as prévias ao Windows.
4. Ao soltar o Alt, `end_switch` fecha a grade, solta as prévias e `wins::activate` dá o foco.

## Defeitos

### Confirmados, com reprodução

| Nº | Gravidade | Como reproduzir | Esperado | Observado |
|---|---|---|---|---|
| 2 (corrigido na 0.5.96) | Alta, foco errado | Deixe o mouse parado no meio da tela e segure Alt+Tab | Escolhe a janela anterior | A grade abre embaixo do mouse e escolhe a que estiver ali |
| 3 | Alta, foco errado | Deixe uma janela "sempre visível" aberta, use outra e toque Alt+Tab | Vai para a janela anterior | Fica na mesma janela |
| 4 | Média, foco errado | Clique em uma janela da grade sem soltar o Alt; outra vem para a frente; solte o Alt | Nada muda | Ativa de novo a que foi clicada |
| 5 | Média | Clique na grade e toque Tab de novo sem soltar o Alt | A grade reaparece | Ela não aparece, e a troca continua às cegas |
| 6 | Média | Na área de trabalho, toque Alt+Tab | Vai para a última janela usada | Pula para a penúltima |
| 7 | Média | A janela escolhida fecha com a grade aberta | O espaço some e a vizinha é escolhida | Fica um quadro vazio, e soltar não troca de janela |
| 8 | Média | A resolução muda com a grade aberta | A grade se ajusta | Ela some, e a troca continua às cegas |
| 9 | Baixa | Ctrl+Alt+Tab ou AltGr+Tab | Fica aberto ao soltar, como no Windows | Age como Alt+Tab e troca ao soltar |
| 10 | Baixa | Procure algo que não existe e toque Tab | A busca continua, sem trocar de janela | A busca é apagada e a lista inteira volta |

Evidência: os casos 2, 3, 4, 6 e 9 estão na execução 2, e o Windows fez o esperado em 2, 3, 6 e 9 na mesma máquina. Os casos 7 e 10 apareceram na execução 2, com a foto do quadro vazio na execução 1. Os casos 5 e 8 são vistos nas fotos.

### Suspeitos: vistos no código, ainda não reproduzidos

- A opção de reflexo nas configurações olha o lado geral da barra, e o desenho olha o lado daquela tela. Com um lado diferente por tela, a opção pode ficar bloqueada ou liberada errado. Veio na 0.5.95.
- "Devolver widgets" limpa a posição em todas as telas, inclusive nas desconectadas, sem avisar.
- Tamanho, ordem de importância e horário das ilhas valem para todas as telas, e a janela de configurações não deixa isso claro.

### Não reproduzidos

- Nº 1, lugar antigo do mouse: **era efeito do modo de teste**, que ignora de propósito a saída do mouse. Sem esse modo, a 0.5.95 acertou a janela. Foi dado como confirmado por engano em 2 de janeiro e retirado no mesmo dia, ao comparar a 0.5.95 e a 0.5.96 nos dois modos.
- Teclas presas: nenhuma em todos os casos.
- Travamento ou fechamento da barra: nenhum.
- Alternador preso ou com lista velha depois de um jogo tomar a tela: não aconteceu. O jogo era uma janela de teste.
- Perda de configurações: arquivos gravados pelas versões 0.5.60, 0.5.80 e 0.5.90 passaram por duas aberturas sem perder nada.
- Vazamento em 100 aberturas: não apareceu.

## Medidas

Máquina sem placa de vídeo: servem para comparar, não para dizer como é em um computador comum.

| Medida | KJH Clean | Windows |
|---|---|---|
| Soltar o Alt até o foco, 3 rodadas de 40 | medianas de 2, 1 e 2 ms; maior 3 ms | não medido em rodadas |
| Tab até o primeiro desenho, 3 rodadas de 20, 3 janelas | medianas de 319, 316 e 316 ms; maior 381 ms | não medido em rodadas |
| Tab até o primeiro desenho, 3 janelas (mediana de 3) | 316 ms | 253 ms |
| Tab até o primeiro desenho, 12 janelas (mediana de 3) | 824 ms | 761 ms |
| Tab até o primeiro desenho, 30 janelas (mediana de 3) | 1930 ms | 1852 ms |
| Tab até o primeiro desenho, 50 janelas (mediana de 3) | 2563 ms | 3070 ms |

"Primeiro desenho" é a primeira mudança no meio da tela. A espera de 90 ms antes da grade está incluída.

| 100 aberturas com 12 janelas | Antes | Depois de 100 | 10 segundos depois |
|---|---|---|---|
| Objetos GDI / USER | 41 / 32 | 41 / 32 | 41 / 32 |
| Identificadores | 573 | 576 | 574 |
| Memória privada | 23,1 MB | 29,6 MB | 23,6 MB |

Parada por 10 s, a barra usou 78 ms de processador antes das aberturas e 16 ms depois delas. Temporizadores e prévias não foram contados diretamente.

## Matriz

| Item | Situação |
|---|---|
| Atualização | Configurações de versões antigas: testadas. Instalação por cima: passou na verificação da 0.5.95 |
| Barra nativa | Passou na verificação da 0.5.95, sem repetir aqui |
| Alt+Tab rápido | Passou: A, B, A, B. Falha com janela sempre visível (3) e a partir da área de trabalho (6) |
| Alt+Tab mantido | Avançar, voltar, seta, Enter, Esc, soltar depois do Esc e clique: passaram. Falhas 2, 4 e 5 |
| Quantidade | 0, 1, 2, 3, 5, 12, 30 e 50 janelas, títulos iguais e compridos: passou |
| Mudanças durante a troca | Abrir outra e fechar outra: passou. Fechar a escolhida: falha 7. Minimizar e mover durante a troca: não testado |
| Teclado | Shift e Esc: passaram. AltGr do ABNT2 só na lógica. Falhas 9 e 10 |
| Telas | Tamanhos e escalas de 100% a 200% só no cálculo da grade. Mudar a resolução: falha 8 |
| Espaço, 4 lados, duas linhas | Cálculos passaram. Nada novo no Windows |
| Falhas de arquivo | Arquivo estragado ou grande demais e erro ao gravar: passaram nos testes do projeto |

## Não testado, com o motivo e o que fazer

- **AltGr do ABNT2 digitando de verdade:** a máquina do GitHub não aceitou o teclado, e o próprio Windows não digitou nada no mesmo teste. Em um computador ABNT2, abra o Bloco de Notas com a barra ligada e digite AltGr+Q, W e E. Deve sair / ? e o símbolo de grau.
- **Duas telas, tela à esquerda da principal e desconectar:** só há uma tela. Ligue a segunda à esquerda, com outra escala, repita os casos de 1 a 3 em cada uma e desconecte o cabo com a grade aberta.
- **125%, 150% e 200% no Windows:** mude a escala, saia e entre na conta e abra o Alt+Tab com 3, 12 e 30 janelas.
- **Alto contraste e movimento reduzido no alternador:** ligue cada um nas configurações do Windows e repita os casos de 1 a 3.
- **Prévia indisponível:** faltou uma janela que recuse a prévia. Abra um aplicativo como administrador e um com conteúdo protegido, e confira se o ícone aparece no lugar.
- **Aplicativos de verdade, jogo em tela cheia, uso da placa de vídeo e música:** precisam de um computador comum.

## Para retomar

- Próximo passo: bloco 1, um defeito por versão, agora pelo 3 (sempre visível).
- Arquivos: `crates/shell/src/input.rs`, `crates/platform/src/wins.rs`, `crates/platform/src/keys.rs` e `crates/shell/src/views/switcher.rs`.
- Riscos: corrigir o 3 mexe na ordem da lista, que também é usada pela barra. Corrigir o 9 mexe no gancho de teclado, onde um erro prende teclas.
- Parado de lado: a bandeja da 0.5.96, no branch local `bandeja-0.5.96` e em `bandeja-0.5.96.patch`.
- Desfazer: reverter os commits do bloco 0. Nada foi publicado.
