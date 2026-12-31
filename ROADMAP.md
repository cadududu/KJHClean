# Andamento

O que já foi feito e o que vem depois, um bloco de cada vez. O detalhe de cada versão está no [CHANGELOG](CHANGELOG.md).

| Bloco | Assunto | Situação |
| --- | --- | --- |
| 1 | Correções críticas e estabilidade | 0.5.81 |
| 2 | Posição e comportamento da barra | 0.5.82 a 0.5.86 |
| 3 | Desempenho | 0.5.87 a 0.5.89 |
| 4 | Controle e personalização | em andamento, desde a 0.5.90 |
| 5 | Perfis e cópia das preferências | |
| 6 | Configurações reorganizadas | |
| 7 | Editor visual de ilhas (0.6.0) | |
| 8 | Documentação e validação final | |

## Bloco 1

- [x] Teste do TeamSpeak que falhou na verificação 215
- [x] Volume do Spotify: o volume do Windows não sobe sem confirmação, e nada é procurado com o cartão fechado
- [x] Pílula da música sempre com a mesma largura
- [ ] Confirmar no Spotify de verdade que o som muda na hora com ele minimizado

## Bloco 2

- [x] Alinhamento com quatro opções claras, sem perder a escolha anterior (0.5.82)
- [x] Reserva de espaço: opção visível e explicada quando não pode ser usada (0.5.82)
- [x] Segunda fileira: espaço pelo tamanho real dos widgets, e aviso de janelas nas duas bordas (0.5.83)
- [x] Vários monitores: menu de juntar ilhas no monitor certo (0.5.84)
- [x] Vários monitores: identificação que continua igual, e esconder e reservar espaço por monitor (0.5.84)
- [x] Vários monitores: posição, espessura e alinhamento por monitor (0.5.85)
- [x] Vários monitores: ilhas, widgets, segunda fileira e tamanho por monitor (0.5.86)
- [ ] Confirmar as configurações por monitor em um PC com duas telas de verdade

## Bloco 3

- [x] Medir só o que está à vista em algum monitor, e parar os segundos com a barra escondida (0.5.87)
- [x] Desenho e memória: não desenhar o que está escondido, e limitar as imagens guardadas (0.5.88)
- [x] Jogos: escolha por aplicativo e barra nos outros monitores (0.5.89)
- [x] Números de antes e depois, com o que não deu para medir anotado

Comparação da 0.5.86 com a 0.5.89 em uma máquina do GitHub, sem placa de vídeo. Cada valor é o do meio de três rodadas de 20 segundos.

| Situação | Trabalho do processador, antes | Depois | Memória privada, antes | Depois |
| --- | --- | --- | --- | --- |
| Parada, configuração de fábrica | 65,2 milhões de ciclos | 67,7 | 21,2 MB | 21,5 MB |
| Quatro medições e segundos à vista | 94,9 | 100,2 | 24,5 MB | 24,4 MB |
| O mesmo com a barra escondida | 66,7 | 30,0 | 20,2 MB | 19,2 MB |
| Jogo em tela cheia | 25,7 | 28,9 | 24,9 MB | 25,2 MB |

O ganho está na barra escondida: menos da metade do trabalho. Nas outras situações a diferença é do tamanho da variação entre as rodadas. A barra aparece em cerca de 45 milésimos de segundo,
antes e depois. Com a barra escondida e um ícone da bandeja mudando dez vezes por segundo, o trabalho caiu de cerca de 773 para 226 milhões de ciclos (0.5.87 e 0.5.88).

Falta medir em um PC de verdade:

- [ ] Uso da placa de vídeo
- [ ] Com música tocando
- [ ] Durante um jogo de verdade, e com o jogo em um de dois monitores
- [ ] Desenhos por segundo

## Bloco 4

- [x] Bloquear layout, com mudança por um momento (0.5.90)
- [x] Prioridade das ilhas quando falta espaço, e ilhas que diminuem antes de sair (0.5.91 e 0.5.92)
- [x] Ilha só durante atividade, e menu com as que não couberam (0.5.93)
- [x] Ícones e aplicativos: indicadores, tamanho e espaço (0.5.94)
- [x] Ícones e aplicativos: força e velocidade da ampliação, distância da borda e reflexo na barra em pé (0.5.95)
- [ ] Bandeja: fixar, ordenar e limitar
- [ ] Esconder sozinha: tempos e sensibilidade da borda

## Para avaliar depois

- Esconder cada fileira de ilhas em separado. Hoje as duas somem e voltam juntas.
- A roda do mouse sobre a pílula muda o volume do Spotify no Windows, e não o de dentro dele.
