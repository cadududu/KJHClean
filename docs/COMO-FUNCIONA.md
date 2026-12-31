# Como o KJH Clean funciona

Este é o mapa do projeto: quais são as partes, que regras as mantêm juntas e os motivos que não dá para descobrir só lendo o código.
Baseado no documento de projeto do [Smooth](https://github.com/fursonek/smooth), traduzido e atualizado com o que mudou no KJH Clean.

- [Regras](#regras) · [Módulos](#módulos) · [Uma tela](#uma-tela) · [Vidro](#vidro) · [Movimento](#movimento) · [Desenho](#desenho)
- [O ciclo principal](#o-ciclo-principal) · [Teclado](#teclado) · [Chamadas](#chamadas) · [O que foi copiado](#o-que-foi-copiado) · [Barra do Windows](#barra-do-windows)
- [Ocultar a barra](#ocultar-a-barra) · [Pastas](#pastas) · [Bandeja](#bandeja) · [Limites de IA](#limites-de-ia-e-notificações) · [Arquivos](#arquivos) · [Para testar](#para-testar)

## Regras

1. **A barra do Windows sempre pode voltar.** Tudo que mexe com ela é escrito supondo que o programa pode morrer na linha seguinte.
2. **Nada roda quando nada acontece.** O programa dorme em `GetMessageW`. O que precisa ser consultado de tempos em tempos, como o uso do
   processador, só é consultado enquanto está na tela.
3. **Quem move é o compositor.** O programa diz onde as coisas devem parar; o compositor do Windows as leva até lá, na taxa de atualização de cada tela.
4. **O que dá para decidir sem o Windows fica em `core`**, com testes.
5. **Nenhum código dentro de outros programas.** Sem injeção, sem ganchos em outros processos e sem arquivos do sistema alterados.

## Módulos

```
motion   molas; sem dependências                  ┐
shapes   cores, paletas, retângulos               ├ MIT ou Apache-2.0, podem ser usados sozinhos
compose  vidro, texto, pequenas partes móveis     ┘
core     configurações, datas, pesquisa, leitores, qual botão é de qual janela
platform janelas, teclas, som, mídia, rede, notificações, barra de tarefas, bandeja
shell    estado, telas, entrada e o ciclo que une tudo
```

`compose` não sabe nada sobre a barra, `platform` não desenha nada e `core` não depende do Windows.

## Uma tela

Cada monitor tem duas janelas que o cobrem por inteiro:

- a janela **visível** guarda a árvore de imagens e deixa todos os cliques passarem;
- a janela de **entrada** é invisível e recortada no formato das ilhas e painéis, então um clique fora delas chega ao que está embaixo.

É esse par único por tela que permite à pílula virar um painel sem redimensionar janela nenhuma. Nenhuma das duas aparece no Alt+Tab.

## Vidro

Um `Glass` é um fundo, um tom, uma borda, uma sombra e o conteúdo. Tudo está ligado por expressões a **cinco números**: x, y, largura, altura e
raio dos cantos. As molas agem nesses números, por isso as partes nunca se separam enquanto a forma muda.

Há três fundos: *ao vivo* (as janelas de trás, desfocadas), *papel de parede* (uma imagem desfocada pintada uma vez, o mais leve) e *sólido*
(também usado quando o Windows está com a transparência desligada).

A sombra tem duas camadas, uma larga e fraca e outra curta. Uma ilha parada usa a versão rasa, com alcance menor que o espaço até a vizinha:
assim nenhuma escurece a outra. Quando a ilha vira painel, a sombra passa para a versão completa.

## Movimento

`motion` descreve molas por frequência e amortecimento e guarda um modelo exato de cada uma em andamento. Se um movimento é interrompido, a próxima
mola começa na posição e na velocidade daquele instante.

Medido na prática, porque a documentação diz outra coisa: o que a animação do Windows chama de `Period` é `1/ω`, e não o tempo de uma oscilação.

- Cada ilha fica em um *transportador* (`compose/play.rs`), que a leva para fora da tela e a traz de volta a partir de onde está o mouse.
- O ícone de um aplicativo são duas imagens: a de fora desliza e cresce sob o mouse, a de dentro reage ao clique e pula.
- Para colocar um valor em algum lugar *na hora*, inicie uma animação de um milissegundo (`glass::put`). Parar a antiga e definir o valor falha de vez em quando.

Se o Windows estiver sem animações, os valores mudam direto e só restam transições curtas.

## Desenho

Uma tela é uma função `fn(&mut Ui)`. Ela se desenha e, na mesma passada, anota do que é feita: áreas clicáveis com ação e nome acessível, e as
partes que se movem. Essa anotação serve para os cliques, o foco do teclado e os leitores de tela. Não existe uma segunda árvore que possa
discordar da imagem.

Tudo que muda tem um tópico (um bit). Uma mensagem marca bits, e uma superfície só é repintada se um deles interessa a ela.

O Direct2D desenha com o WARP, o rasterizador por software do Windows: as imagens são pequenas e mudam pouco, e só o driver de vídeo levaria o programa de
31 para 110 MB. O desfoque e as molas continuam na placa de vídeo.

## O ciclo principal

```
esperar → as janelas anotam eventos em uma fila → eventos e mensagens das threads
mudam o estado e marcam tópicos → repintar o que interessa → publicar os nomes
para leitores de tela → esperar
```

O procedimento de uma janela só anota o que aconteceu. Nada volta a entrar no programa no meio de uma mudança, e por isso basta um único `App`, sem travas.
O trabalho lento (arquivos, rede, ícones, som) fica em outras threads e responde com mensagens.

## Teclado

O gancho de teclado tem uma thread só para ele e executa apenas uma pequena máquina de estados (`platform/keys.rs`, testada tecla por tecla). Ele só
reconhece os atalhos: nada do que você digita é guardado. Para o idioma do teclado, ele só avisa que Win+Espaço, Alt+Shift ou Ctrl+Shift foi solto, e
o programa pergunta ao Windows qual é o idioma (`platform/typing.rs`). Soltar uma tecla sempre vai para quem a recebeu, senão o Ctrl ficaria preso em todos os programas.

As combinações escolhidas ficam na seção `[keys]` do `config.toml`, escritas como `Win+Shift+A` (`core/keys.rs`). O gancho recebe só os números delas
(`BOUND`). Enquanto você escolhe uma nova, e por dez segundos no máximo, a tecla apertada vai para as configurações em vez dos programas (`CHOOSING`).

Com um jogo em tela cheia, ele só responde à tecla Windows e aos atalhos com ela (`App::hold_keys`). Com *Tecla Windows nos jogos* desligada, o gancho é
removido por completo; quem abre então é o Iniciar do Windows, e a barra aparece junto com ele (`App::wanted_over`).

Ao abrir algo pelo Iniciar, a primeira janela nova é trazida para a frente (`App::expect`). Se o teclado já foi para outro lugar, nada acontece.

## Chamadas

A ilha *Chamada* usa só o misturador de volume do Windows (`platform/voice.rs`): há chamada quando um programa conhecido está com o microfone aberto. Os
programas reconhecidos estão em `core/voice.rs`. Ela olha a cada três segundos, e a cada dois durante a chamada; sem a ilha na barra, nada roda. A lista do
Windows de quem usa o microfone avisaria sozinha, mas em alguns PCs ela fica meses parada.

O mudo do microfone o Windows esquece sozinho quando a chamada acaba. O do som ele guarda, então o programa anota em `silenced.txt` o que desligou
e devolve no fim da chamada, ao fechar ou, se travou, na próxima vez que abrir.

Com dois programas ao mesmo tempo, vale o que abriu o microfone por último (`core/voice.rs`, `Calls`).

*Mudo dentro do TeamSpeak* vem desligado. Ligado, com a ilha na barra e o TeamSpeak aberto, `platform/teamspeak.rs` fala com os *Remote Apps* dele em
`127.0.0.1:5899`, sem sair do PC. Só são enviados o nome do programa e o aperto de um botão, que você liga ao mudo no TeamSpeak. Da resposta fica
apenas se você está mudo. A permissão fica em `teamspeak.key`, lacrada pelo Windows. O microfone é desligado primeiro no Windows; quando o TeamSpeak confirma, o
Windows devolve.

## O que foi copiado

`core/stash.rs` guarda a lista e `shell/clips.rs` cuida do resto. Cabem 60 imagens e 150 outros itens, sem contar os que você fixou. Itens não fixados
expiram, e códigos de login nunca vão para o disco. O que um gerenciador de senhas marca como privado é ignorado.

Colar é uma espera curta: o item vai para a área de transferência, a janela anterior recebe o teclado de volta e o Ctrl+V só é enviado quando
*todas as teclas estão soltas*. Um Enter ainda pressionado enviaria a mensagem em um chat.

Arrastar um item para fora usa uma thread própria (`shell/take.rs`). Só a cópia é oferecida, então nenhum programa consegue tirar o arquivo da lista.

## E-mail

Só existe quando há uma conta conectada: sem ela, não há thread nem conexão. `core/imap.rs` conversa com o servidor e `core/mail.rs` acha o código; os
dois são testados sem rede. `platform/mail.rs` abre a conexão pelo `StreamSocket` do Windows, que exige TLS 1.2 ou mais novo e confere o certificado.

- A caixa é aberta com `EXAMINE` e as mensagens vêm com `BODY.PEEK`: procurar códigos e mostrar a lista não altera nem marca nada como lido.
- Quando você abre uma mensagem no painel, `Session::open_one` busca só ela (até 512 KB) e `Session::mark_read` a marca como lida: a caixa abre com `SELECT` só para esse
  comando e volta para `EXAMINE`. É a única mudança que o programa sabe fazer na caixa.
- Com o aviso ligado, `Session::noise` pergunta ao Gmail quais das mensagens novas são promoção ou rede social (`X-GM-RAW`), e essas não avisam.
- A resposta sai por `smtp::send`, em uma conexão criptografada (`smtp.gmail.com`, porta 465) que existe só para ela. Endereços e assunto são conferidos ou codificados, para que
  nada escrito em um e-mail vire um comando.
- `mail::Page` tira do HTML só o texto. Imagens, links e programas da página nunca são carregados, e dos anexos aparece só o nome.
- Entre uma mensagem e outra a conexão dorme em `IDLE`. Ela é refeita a cada nove minutos, para notar uma conexão que morreu com o PC suspenso.
- Da mensagem só saem o remetente e o código. O resto nunca deixa a thread.
- Se o servidor recusa a senha, o programa para de tentar. Insistir bloquearia a conta.
- Com a ilha *E-mail* na barra, `Session::list` pede só o remetente, o assunto, a hora e as marcas das 50 mensagens mais novas, e de novo quando algo muda na caixa.
  Sem ela, essa lista não é pedida. Ligar a ilha acorda a conexão que dorme em `IDLE`.
- A senha só vai para o Gerenciador de Credenciais (`KJH Clean/mail/…`) depois que o servidor a aceita. Com `--try`, nunca vai.

## Cofre de senhas

Só existe para quem coloca a ilha *Senhas* na barra e cria um. `core/safe.rs` cuida do conteúdo e do formato do arquivo, `platform/safe.rs` da criptografia, feita pelo próprio
Windows, e `shell/safe.rs` de abrir e trancar.

- A chave vem só da senha mestra: PBKDF2 com SHA-512, um milhão de rodadas e um sal aleatório. Nem a senha mestra nem a chave vão para o disco.
- O arquivo `senhas.kjh` é lacrado com AES-256-GCM, que também percebe qualquer mudança. Cada gravação usa um número aleatório novo.
- De propósito, ele não usa a proteção de dados do Windows dos outros arquivos: assim uma cópia dele continua abrindo depois de formatar o PC.
- A chave só fica na memória com o cofre aberto. Ele tranca depois de 5 minutos sem uso, quando a tela apaga e quando o Windows é bloqueado.
- A senha copiada leva as marcas que a deixam fora do histórico do Windows e da nuvem. Depois de 30 segundos, ou ao fechar o programa, ela é apagada, se ainda estiver lá.
- Trocar a senha mestra cria uma chave nova, com outro sal, e grava tudo de novo. As cópias feitas antes continuam com a senha anterior.
- Uma cópia é o mesmo arquivo lacrado. Ela só pode voltar onde não há cofre (`safe::bring`).
- Para começar de novo sem a senha mestra, só apagando `senhas.kjh`, com tudo o que há nele.

## Barra do Windows

1. `hide` grava o estado atual em `taskbar.txt` e só então esconde a barra. Enquanto esse arquivo existe, há algo a devolver.
2. Um processo guardião espera o principal terminar, por qualquer motivo, e devolve a barra. Ele não pertence à árvore do principal, então
   "Finalizar árvore de processos" não o alcança. Se o Explorer estiver fora do ar, ele insiste por dez minutos.
3. O guardião também pergunta à janela principal, a cada dez segundos, se ela está viva. Depois de cinco silêncios seguidos, uns 25 segundos, ele a
   encerra, devolve a barra do Windows e abre o programa de novo. Se ela congelar antes de dois minutos aberta, fica só a barra do Windows.
4. Se os dois morrerem, a próxima abertura (ou `kjh-clean --restore`) encontra o arquivo.
5. Se o Explorer reiniciar, a barra nova é escondida de novo.

Os pedidos ao Explorer saem por uma thread separada: a interface nunca espera por ele.

## Ocultar a barra

Uma tela mostra uma de quatro coisas (`Side` em `shell/overlay.rs`): a barra inteira, só a pílula, só um painel ou nada. Uma função pura decide isso.

- As ilhas formam uma fila no centro, à esquerda ou à direita. A pílula sozinha fica no mesmo alinhamento.
- Uma faixa fina na borda chama a barra. Ela acompanha a escala da tela e fica acima das outras janelas.
- Em tela cheia a borda é toda do outro programa, sem essa faixa. Janelas transparentes que deixam o clique passar não contam como tela cheia.
- Para perceber janelas que se aproximam, o programa ouve o fim de cada movimento e confere tudo a cada dois segundos.

## Mover janelas

Uma miniatura arrastada para fora da barra vira um cartão que segue o mouse. O contorno mostra onde a janela vai parar; sem contorno, soltar não muda nada.
Os pedidos são postados, nunca enviados, então um programa travado não leva a barra junto.

## Pastas

Uma pasta é só uma lista de aplicativos nas configurações (`bar.folders`). A barra é montada a cada vez: `entries`, em `core/tasks.rs`, transforma os
aplicativos abertos e fixados em lugares, e a pasta fica onde estaria o primeiro dos seus aplicativos. Assim existe uma única ordem.

- O aplicativo arrastado entra na pasta se descansar 180 ms sobre o meio de outro. Só depois do meio os dois trocam de lugar.
- Se o Windows interromper o arraste, nada é agrupado.
- Uma pasta com um aplicativo só volta a ser esse aplicativo (`Config::repair`).

## Junto com o Windows

O Explorer abre um por um os programas da chave `Run`, e quem está no fim da lista espera pelos outros. Por isso, *Iniciar com o Windows* também cria uma tarefa
da própria pessoa no Agendador de Tarefas (`platform/logon.rs`), que não passa por essa fila.

- A entrada em `Run` continua decidindo se o programa abre. Sem ela, ou desligada no Gerenciador de Tarefas, a tarefa não faz nada.
- Se a tarefa não puder ser criada, a entrada em `Run` ainda abre o programa, só que mais tarde. Quem chega em segundo sai sem abrir nada (`--logon`).
- A tarefa roda com os direitos normais da pessoa, nunca como administrador. Se o Explorer ainda não tem uma barra, o programa espera por ela.
- Desligar a opção ou desinstalar apaga a tarefa.

## Iniciar

O Iniciar flutua sobre o meio da ilha dos aplicativos (`layout::start_anchor`), e o botão dele fica sempre embaixo.

- Os fixados são os escolhidos aqui (`bar.start_pins`). Enquanto não há nenhum, são os do menu Iniciar do Windows e, na falta deles, os da barra de tarefas.
  Quem os escreve é o próprio Windows, com o mesmo componente do comando `Export-StartLayout` (`platform/apps.rs`).
- `core/start.rs` separa os aplicativos das ferramentas do Windows, dos ajustes de componentes e dos desinstaladores. Eles só saem da lista: a pesquisa
  encontra todos.

## Bandeja

Os programas mandam seus ícones para a janela de classe `Shell_TrayWnd`. O KJH Clean cria uma com o mesmo nome na frente da do Explorer, lê cada pedido e
o repassa sem alterar, então o Explorer continua em dia. O formato não é documentado pela Microsoft; a fonte foram as anotações do projeto
[ManagedShell](https://github.com/cairoshell/ManagedShell) (Apache-2.0). O leitor aceita quaisquer bytes sem quebrar.

## Limites de IA e notificações

Os limites são lidos de arquivos locais, nunca pedidos com a sua conta, e **vêm desligados**. `core/usage.rs` transforma cada fonte no mesmo formato: T3 Code,
Codex, a linha de status do Claude Code e arquivos ou endereços seus. O banco do T3 Code é aberto somente para leitura, e a consulta pede títulos e
estados, nunca as mensagens.

O Windows entrega o texto de uma notificação, mas não a imagem. Ela vem de `wpndatabase.db`, também aberto somente para leitura.

O Windows não deixa um leitor de notificações apertar os botões delas. O KJH Clean faz o que o próprio Windows faz no clique: chama a classe que o programa
registrou para isso (`INotificationActivationCallback`) ou segue o link do botão, menos os que apontam para arquivos. Botões que precisam de um texto ou de
uma escolha ficam de fora, e *Responder* abre a conversa. Se o programa não registrou nada, ele só é aberto.

## Desinstalar programas

O Windows não liga a lista de aplicativos à de desinstaladores. `core/removal.rs` faz essa ligação pelo nome, pelo programa e pela pasta; em caso de dúvida,
o menu leva a *Aplicativos instalados*. O KJH Clean sempre pergunta antes, e o aplicativo só é dado como removido quando o registro dele some.

## Luz no vidro

A luz (`compose/glass.rs`, `shine`) são dois degradês que mudam de lugar: um dentro do vidro e outro na borda. Quem move é o compositor do Windows, então nada
é redesenhado. Vem desligada (`shine` em `config.toml`). Ligada, é criada na primeira vez que o mouse passa por um vidro, muda no máximo cerca de cem vezes por segundo e se apaga quando ele sai.

## Temas

Um tema (`core/themes.rs`) é um arquivo TOML pequeno, com `kjh-theme = 1` e só os campos de aparência: tema, vidro, tintura, destaque, cor do vidro, sombras, fonte e
movimento. Ao abrir um, tudo o que não for desses campos é ignorado, valores errados voltam ao padrão e o tamanho é limitado a 64 KB. Um arquivo de um
desconhecido não consegue, portanto, mudar atalhos, endereços ou qualquer outra configuração.

Desfazer e refazer (`core/dress.rs`) guardam só esses campos e o formato da barra, até quarenta passos, na memória. Nada disso vai para o disco.

## Arquivos

Em `%LOCALAPPDATA%\KJH Clean` (ou na pasta indicada em `KJH_HOME`):

| Arquivo | O que guarda | Criptografado |
|---|---|:-:|
| `config.toml` | configurações; um valor errado volta ao padrão sozinho | não |
| `todos.json`, `events.json`, `stash.json`, `screen.json` | tarefas, compromissos, itens copiados e tempo de tela | sim |
| `senhas.kjh` | o cofre de senhas, se você criou um | sim, com a senha mestra |
| `stash\` | imagens copiadas | não |
| `timer.json` | o timer em andamento, só durante um reinício | sim |
| `taskbar.txt` | existe só enquanto a barra do Windows está oculta | não |
| `start-layout.json` | os fixados do menu Iniciar do Windows, como o Windows os escreve | não |
| `claude.json` | os últimos limites informados pelo Claude Code, se conectado | não |
| `*.bad` | cópia de um arquivo que não pôde ser lido; nada é apagado | como o original |
| `avisos.txt` | quais arquivos foram postos de lado, só os nomes | não |
| `crash.txt` | a última falha, se houve; não é enviada a lugar nenhum | não |

A criptografia é a proteção de dados do Windows, ligada ao seu usuário (`platform/vault.rs`), menos a do cofre de senhas. Todo arquivo é gravado ao lado do antigo e só então trocado,
então uma queda de energia deixa a versão antiga ou a nova, nunca metade.

## O que vem de fora

- **Outra cópia do programa** (`shell/calls.rs`): "apareça" e "feche" chegam por um *named pipe* que só aceita o mesmo usuário, com a mesma confiança do
  Windows. Mensagens de janela nunca são obedecidas.
- **Internet** (`platform/web.rs`): só `https://`, no máximo cinco redirecionamentos, cada um conferido, e nenhum endereço local. Há limite de tamanho e de tempo.
- **Itens copiados e imagens** (`platform/clipboard.rs`, `platform/image.rs`): tamanhos são conferidos antes de qualquer leitura ou reserva de memória.
- **Arquivos** (`core/store.rs`): há um limite, e o que não pôde ser lido nem guardado nunca é sobrescrito.

## Para testar

- `kjh-clean --try` abre ao lado da barra do Windows, sem pegar atalhos. Tudo o que ele grava vai para uma pasta temporária, apagada ao fechar
  (`trial.rs`).
- `kjh-clean --render <tela> saida.png [light] [scale=1.5] [wall=foto.jpg] [present]` desenha uma tela com dados inventados, sem abrir janela: `cover`, `bar`,
  `bar-more`, `home`, `music`, `month`, `notes`, `start`, `search`, `clips`, `shot`, `quick`, `quick-desktop`, `wifi`, `sound`, `weather`, `switcher`, `folder`, `settings-look`,
  `widget-clocks`, `pill-timer`…
- `KJH_HOME` define a pasta de dados. Duas cópias com pastas diferentes podem rodar juntas.
- `KJH_SCREEN=1` usa só aquele monitor, contando do 0. `KJH_TEST=1` é para testes automáticos: o programa não pega o foco nem a área de transferência.

## Deixado de fora de propósito

- **Assistente de conversa**: exigiria chaves de acesso e um bom motivo para estar em uma barra.
- **Win+Tab e áreas de trabalho virtuais**: o Windows não oferece uma interface pública para isso.
