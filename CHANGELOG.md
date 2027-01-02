# Mudanças

## KJH Clean 0.5.97

### Corrigido

- **Letra que não aparecia em algumas músicas.** O Spotify às vezes informa uma duração menor que a da música, e a letra não era encontrada. Agora o KJH Clean procura de novo pelo nome e pelo
  artista e escolhe a mesma gravação. Também encontra músicas com "feat.", "Remastered" ou vários artistas no nome.
- **Letra depois de uma falha de conexão.** Se o LRCLIB não responder, o KJH Clean tenta outra vez durante a música, em vez de desistir.

## KJH Clean 0.5.96

### Corrigido

- **Alt+Tab e mouse parado.** Com o mouse parado no meio da tela, o Alt+Tab escolhia a janela que aparecia embaixo dele, em vez da anterior. Agora o mouse só escolhe depois que se move.

## KJH Clean 0.5.95

### Novo

- **Distância da borda da tela.** Em *Configurações → Barra* dá para encostar a barra na borda ou afastar até 32 pixels. As janelas maximizadas acompanham.
  O estilo Clássica fica sempre encostado, e a tela explica isso.
- **Força e velocidade da ampliação.** Escolha quanto os ícones crescem perto do mouse e com que rapidez.

### Melhorado

- **Reflexo dos ícones.** Com a barra em pé, a opção agora aparece desativada e diz o motivo, em vez de ligar sem efeito.

## KJH Clean 0.5.94

### Novo

- **Indicador de aplicativo aberto.** Em *Configurações → Barra → Aplicativos* dá para escolher entre linha expandida (como era), ponto, linha curta, fundo destacado e desativado. Todos diferenciam
  o aplicativo em uso e o que tem várias janelas. Desativado, só aparece quando um aplicativo chama você.
- **Tamanho dos ícones.** Pequeno, normal ou grande, sem mudar a altura da barra.
- **Espaço entre aplicativos.** Agora separado do espaço entre as ilhas. Puxar o lado da ilha dos aplicativos muda só ela.

## KJH Clean 0.5.93

### Novo

- **Ilha só quando houver algo para mostrar.** Timer, tarefas, e-mail, próximo compromisso, bateria dos aparelhos e senhas podem aparecer só durante a atividade. Clique na ilha em
  *Configurações → Ilhas* para ligar. Vem desligado. Downloads, chamada e bateria já funcionam assim sozinhas.
- **Ilhas que não couberam.** Quando falta espaço e alguma ilha sai da barra, um *+1* discreto aparece no fim dos aplicativos. Um clique mostra quais são e abre qualquer uma delas.

## KJH Clean 0.5.92

### Corrigido

- **Ilhas compactas que ficavam trocando de tamanho.** Na 0.5.91, com pouco espaço na barra, uma ilha que tinha diminuído podia voltar ao tamanho cheio sem caber e ser cortada, e diminuir de
  novo na atualização seguinte. Agora o tamanho fica estável.

## KJH Clean 0.5.91

### Novo

- **Prioridade das ilhas.** Clique em uma ilha em *Configurações → Ilhas* e escolha o que acontece com ela *Quando faltar espaço*: *Essencial* fica até o fim, e *Sai primeiro* dá lugar antes das
  outras. Se nada for escolhido, todas valem o mesmo.

### Melhorado

- **As ilhas diminuem antes de sumir.** Em uma tela estreita, ou com muitos aplicativos abertos, as ilhas ficam compactas para caber. Só depois disso alguma sai. Antes elas sumiam direto.

## KJH Clean 0.5.90

### Novo

- **Bloquear layout.** Impede que ilhas, widgets e aplicativos da barra mudem de lugar, de tamanho ou de grupo ao arrastar sem querer. Fica em *Configurações → Barra → Bloquear layout* e no
  menu do botão direito da barra. Vem desligado.
- **Mudar por um momento.** Com o layout bloqueado, o menu da barra libera as mudanças sem desligar o bloqueio. Ele volta sozinho após dois minutos sem mudanças, ou quando você terminar.

## KJH Clean 0.5.89

### Novo

- **Jogos por aplicativo.** Em *Configurações → Geral → Jogos*, escolha um programa aberto e diga que ele é um jogo. Para um que foi confundido com jogo, marque *Não é jogo*, e ele passa a
  ser tratado como um vídeo em tela cheia. *Automático* volta ao reconhecimento de sempre.
- **Barra nos outros monitores durante o jogo.** A nova opção *Manter a barra nos outros monitores* esconde a barra só na tela do jogo. Nas outras ela continua funcionando, com cliques e
  medições. Vem desligada.

### Corrigido

- **Barra parada no segundo monitor durante um jogo.** Ela continuava aparecendo lá, mas sem responder a cliques e com os números congelados. Agora ela se esconde em todas as telas, como a
  opção diz, ou funciona de verdade se você ligar a opção nova.

## KJH Clean 0.5.88

### Melhorado

- **O que está escondido não é mais desenhado.** Com a barra escondida, as mudanças do relógio, da rede, do som e dos ícones da bandeja esperam e são desenhadas de uma vez quando ela volta.
- **Imagens guardadas com limite.** Ícones, miniaturas, fotos e papéis de parede que não estão mais na tela ocupam no máximo 24 MB. Os que ficaram mais tempo sem uso saem primeiro. Antes só a
  quantidade era contada, e com muitas miniaturas a memória podia passar de 100 MB.
- **Ícones da bandeja reaproveitados.** Quando um programa muda o ícone dele, só essa imagem é refeita, e não a de todos.
- **Ilha que não coube não é medida.** Memória, processador, discos e rede param de ser acompanhados quando a ilha ficou de fora por falta de espaço.

## KJH Clean 0.5.87

### Melhorado

- **Só é medido o que está à vista.** Memória, processador, discos, rede, temperatura, aparelhos, downloads e o tempo da chamada só são acompanhados se a ilha está em uma barra que aparece
  agora. Antes, bastava a barra aparecer em um monitor para tudo ser medido, mesmo que a ilha estivesse só na tela escondida. Os downloads eram procurados até com a barra escondida.
- **Com a barra escondida, os segundos param.** O relógio com segundos e o timer não acordam mais o programa a cada segundo quando ninguém os vê. O timer continua avisando na hora certa.

## KJH Clean 0.5.86

### Novo

- **Ilhas próprias em cada monitor.** Em *Configurações → Barra → Cada monitor*, ligue *Ilhas próprias*. A ordem, os widgets soltos, a segunda fileira, os lugares e as ilhas juntas
  passam a valer só naquela tela. Comece com as mesmas de antes e mude na página *Ilhas* ou arrastando na própria barra. Vem desligado.
- **Tamanho por monitor.** Cada tela com configurações próprias pode ter a barra e os painéis menores ou maiores que as outras.

### Melhorado

- **Um widget que só existe em um monitor desconectado não é mais medido.** Ele volta a funcionar quando o monitor é ligado de novo.

## KJH Clean 0.5.85

### Novo

- **Posição, alinhamento e espessura por monitor.** Em *Configurações → Barra → Cada monitor*, ligue *Este monitor é diferente* e escolha onde a barra fica nessa tela, como ela se alinha e
  a espessura. Por exemplo: embaixo no monitor principal e de lado no segundo. Vem desligado, e o botão *Copiar* repete tudo nos outros monitores.
- **Arrastar a barra para outro lado respeita o monitor.** Se a tela tem configurações próprias, só a barra dela muda de lugar.

## KJH Clean 0.5.84

### Novo

- **Cada monitor pode esconder a barra do seu jeito.** Com mais de um monitor, *Configurações → Barra* mostra a parte *Cada monitor*. Escolha a tela e decida se a barra se esconde nela e
  se guarda espaço. Tudo vem desligado: sem mexer ali, todos os monitores continuam iguais. Um botão copia a escolha para todos.
- **O monitor é lembrado depois de desconectado.** A escolha volta quando ele é ligado de novo na mesma entrada do computador.

### Corrigido

- **O menu de juntar ilhas usa a ordem do monitor clicado.** Com ilhas diferentes nos outros monitores, ele oferecia as vizinhas do monitor principal.

## KJH Clean 0.5.83

### Melhorado

- **Cada fileira de ilhas reserva o espaço de que precisa.** Antes, a segunda fileira reservava sempre o mesmo que a barra, e uma ilha aumentada ficava por cima das janelas maximizadas.
  Agora vale a maior ilha de cada fileira, e o espaço muda quando você solta a ilha, não durante o ajuste. Ilhas que só aparecem às vezes contam sempre, para as janelas não ficarem mudando
  de tamanho.
- **A segunda fileira também conta para esconder a barra.** Em *Se atrapalhar*, uma janela encostada em qualquer uma das duas fileiras esconde a barra. Para chamar de volta, leve o
  mouse até a borda da barra ou até a borda onde a ilha estava. O resto da borda continua livre para os botões das janelas.

### Corrigido

- **Ilhas demais na segunda fileira não saem mais da tela.** Se não couberem, as últimas ficam escondidas e voltam quando houver espaço, por exemplo em uma resolução maior.

## KJH Clean 0.5.82

### Melhorado

- **O alinhamento da barra virou uma escolha só, com desenhos.** São quatro opções: *Esquerda*, *Centro da barra*, *Centro dos aplicativos* e *Direita*. Na barra em pé, os lados se chamam
  *Em cima* e *Embaixo*. A opção *Manter a dock sempre no centro* agora é o *Centro dos aplicativos*, e quem já usava continua igual.
- **As opções que não podem ser usadas agora continuam na tela, com o motivo.** *Reservar espaço para a barra* explica quando a barra se esconde sozinha, quando a barra do Windows está
  ligada ou quando você só está experimentando. *Mostrar a área de trabalho pelo canto* avisa que precisa do espaço reservado. A sua escolha volta a valer depois.
- **Ilhas com lugar próprio avisam que não seguem o alinhamento**, ao lado do botão que devolve todas para a fila.

### Corrigido

- **Desligar a dock no centro não apaga mais o seu alinhamento.** Quem usava a barra à esquerda ou à direita voltava para o centro.

## KJH Clean 0.5.81

### Corrigido

- **O volume do Spotify não dá mais saltos.** Antes, mexer no cartão da música podia colocar o Spotify em 100% no volume do Windows, mesmo sem ele ter aceitado o novo valor. Agora o
  volume do Windows fica como estava. Ele só vai a 100% se você levar o controle até o fim e o Spotify confirmar.
- **O cartão mostra quando o Spotify ainda não confirmou.** O controle fica mais apagado até o Spotify mostrar o mesmo valor. Com ele minimizado, isso pode durar até a janela abrir. Se o
  ajuste falhar, o controle volta ao valor de verdade, e o mudo só é desligado depois que o Spotify recebe o novo volume.
- **Com o cartão fechado, o KJH Clean não procura mais o volume do Spotify.** Antes, ele podia procurar a cada 3 segundos. Fechar o KJH Clean durante a procura também não deixa a janela
  do Spotify invisível.
- **A pílula da música não muda mais de largura sozinha.** Com *Mostrar só a letra na pílula* ligado, ela encolhia 80 pontos enquanto a letra carregava ou quando a música não tinha letra. Os
  botões e os desenhos do som também mudavam a largura em 8 pontos. A largura que você escolher vale em todos os casos.
- **A ligação com o TeamSpeak termina sempre.** Às vezes, ao desligar a opção, a conexão ficava aberta. Era isso que fazia um teste falhar de vez em quando.

## KJH Clean 0.5.80

### Novo

- **Escolha o que entra em cada pasta da barra.** O lápis na pasta, ou *Escolher os aplicativos* no botão direito, mostra os aplicativos da barra para marcar e desmarcar. No botão
  direito de um aplicativo, *Criar uma pasta com…* faz uma pasta nova sem precisar arrastar.
- **Pastas que abrem dentro da barra.** Os aplicativos aparecem ao lado da pasta, e outro clique nela fecha. Se não houver espaço, abre o painel de sempre. Vem desligado: *Configurações
  → Barra → Abrir pastas dentro da barra*.
- **Ilhas em cima e embaixo ao mesmo tempo.** Com *Widgets em qualquer lugar da tela* ligado, solte uma ilha na borda oposta à barra e ela entra em uma segunda fileira alinhada. Vale
  também para a ilha do relógio. As janelas maximizadas param antes dela. O botão direito na ilha também leva para lá e traz de volta.
- **A bateria de muito mais aparelhos aparece.** Agora entram mouses e teclados da Razer, fones e mouses da SteelSeries, aparelhos sem fio da Corsair, controles de PlayStation 4 e 5,
  mais modelos da HyperX, Glorious Model O, VAXEE e várias marcas com chips CompX e SONiX, como DAREU, Hator, Redragon, AJAZZ, AULA e EPOMAKER.
- O KJH Clean só pergunta o nível da bateria e não muda nada no aparelho. A maioria desses modelos ainda não foi testada com o aparelho de verdade: se o seu não aparecer, use *Falta um
  aparelho? Copiar detalhes* e abra um problema no GitHub.

### Corrigido

- **A barra antiga do Windows não deve mais aparecer ao entrar.** Com *Iniciar sem a barra antiga* ligado, reiniciar pelo botão do KJH Clean podia trazê-la de volta no início seguinte.
  Agora cada barra do Windows também é escondida assim que surge, em todas as telas.
- **O volume do Spotify deve funcionar com ele só em segundo plano.** Minimizado, coberto ou escondido perto do relógio, o cartão da música acha o volume de dentro do Spotify sem mostrar a
  janela e sem tirar você do que está fazendo. O controle foi achado no Spotify de verdade, mas ainda falta confirmar que o som muda na hora.

## KJH Clean 0.5.79

### Melhorado

- **A barra aparece bem antes quando o Windows inicia.** O Windows abre os programas de inicialização um por um, e o KJH Clean podia ficar no fim da fila, atrás de outros mais pesados.
  Em um PC com 13 programas na lista, ele só começava 22 segundos depois. Agora ele abre assim que a barra do Windows existe, sem esperar os outros.
- **Vale para quem já usa *Iniciar com o Windows*,** sem mudar nada nas configurações. A troca é feita na primeira vez que esta versão abre, e o efeito aparece no início seguinte do Windows.
- Para isso, o KJH Clean cria uma tarefa no Agendador de Tarefas, só para o seu usuário e sem direitos de administrador. Desligar a opção, aqui ou no Gerenciador de Tarefas, continua
  valendo, e desinstalar apaga a tarefa.

## KJH Clean 0.5.78

### Corrigido

- **O cartão da música não fecha mais quando você arrasta o volume do Spotify.** A cada mudança, o Windows trazia a janela do Spotify para a frente, e o cartão fechava no meio.
- **O volume responde mais rápido**, porque o Windows não troca mais de janela a cada mudança.

## KJH Clean 0.5.77

### Novo

- **Ilhas em qualquer ponto da barra.** Arraste cada ilha para onde quiser, sem ficar agrupada com as outras. As demais não saem do lugar. Puxe a lateral de um widget
  para deixá-lo maior ou menor. O botão direito devolve a ilha para a fila. Vem desligado; ligue em *Configurações → Barra*.
- **As Configurações aparecem na dock.** Enquanto estão abertas ou minimizadas, elas têm um ícone próprio. Um clique abre ou minimiza, e o botão direito fecha.

### Mudou

- **Dois menus no lugar de um grande.** Um sino junto das horas mostra quantas notificações há e abre notificações, itens copiados, tarefas e calendário. A rede e o volume
  abrem só o painel rápido.

## KJH Clean 0.5.76

### Corrigido

- **O volume do cartão da música agora é o mesmo de dentro do Spotify.** Antes, o cartão mexia só no volume do Windows, e os dois mostravam números diferentes. Mudou em um, muda no outro.
- **Funciona com o Spotify coberto ou minimizado**, depois que a janela dele aparecer na tela uma vez com o KJH Clean aberto. Até lá, o cartão usa o volume do Windows, como antes.
- Não pede login e não envia nada: o KJH Clean move o controle da janela do Spotify, do mesmo jeito que um leitor de tela faria. Só começa quando você abre o cartão da música com o
  Spotify tocando.

## KJH Clean 0.5.75

### Corrigido

- **O próximo verso sobe em vez de recomeçar.** Em *Mostrar só a letra*, o verso de baixo agora desliza para a linha de cima, cresce e ganha a cor no caminho. Só o verso seguinte entra
  embaixo. Antes, ele sumia e aparecia de novo, palavra por palavra.

## KJH Clean 0.5.74

### Corrigido

- **O desenho do som se mexe mesmo com os efeitos de animação do Windows desligados.** Antes, ele ficava parado sem explicar o motivo. No *modo leve*, ele continua parado.
- **Som baixo demais não vira mais um traço reto.** Quando o Windows informa quase nada do volume, o desenho faz um movimento próprio enquanto a música toca.
- Nenhum som é gravado nem enviado.

## KJH Clean 0.5.73

### Novo

- **Falta um aparelho?** No painel da bateria dos aparelhos, um botão copia os detalhes do que está ligado no PC e do que cada receptor respondeu, para você colar em uma mensagem.
  Sem número de série, sem teclados e sem enviar nada sozinho.

### Corrigido

- **O fone MCHOSE V9 PRO pode aparecer na bateria dos aparelhos.** O receptor dele podia ser descartado antes da pergunta. Falta confirmar com o fone de verdade.
- **Nenhum verso sai cortado no cartão da música.** Com as letras ligadas, a letra inteira fica no lugar da capa e acompanha o verso cantado. Frase longa continua na linha de baixo.
- **Na pílula, em *Mostrar só a letra*, o verso longo cabe inteiro.** Ele usa as duas linhas e diminui um pouco se precisar. A pílula não cresce.
- **O botão das letras mostra a letra.** No cartão da música, ele troca entre a letra e a capa. Ele não
  desliga mais as letras. Com elas desligadas, abre as configurações já na opção *Letras de música*, marcada na tela. O desenho dele agora são linhas de texto com uma nota.
- **Saiu o botão de voltar do cartão da música,** que abria o menu das horas.

### Melhorado

- **A letra da música troca com suavidade.** O verso que passou sobe e some, e o novo entra palavra por palavra. Vale para a pílula e para os cartões da música. Com as animações do
  Windows desligadas, ou no modo leve, as palavras aparecem aos poucos sem se mover.

## KJH Clean 0.5.72

### Novo

- **Menu para os aplicativos em segundo plano.** O botão direito em um ícone da bandeja agora abre um menu com *Abrir*, *Mais ações* (o menu do próprio programa), *Esconder da
  lista*, *Mostrar na pasta* e *Finalizar tarefa*. <kbd>Shift</kbd> + botão direito vai direto para o menu do programa.
- **Esconda os que você não usa.** Esconder tira o ícone da lista, mas não fecha o programa. Eles ficam em *Escondidos da lista*, no fim do painel rápido: um clique mostra, e o
  botão direito traz de volta.

### Melhorado

- **O nome de cada programa** aparece embaixo do ícone no painel rápido.

## KJH Clean 0.5.71

### Novo

- **Escolha onde as notificações aparecem.** Perto do relógio, como sempre, ou em um de seis lugares da tela: em cima ou embaixo, à esquerda, no centro ou à direita. Elas não
  cobrem a barra e desviam de um painel aberto. Para mudar: *Configurações → Notificações → Onde aparecem as notificações*.
- **Brilho suave.** Uma luz na cor do tema pulsa duas vezes atrás da notificação quando ela chega. Vem desligado, na mesma página, e não aparece com as animações do Windows
  desligadas nem no modo leve.

## KJH Clean 0.5.70

### Corrigido

- **Ampliar ícones funciona em qualquer PC.** Com as animações do Windows desligadas, ou no modo leve, a opção aparecia ligada, mas os ícones não cresciam. Agora vale só o que está
  em *Configurações → Barra → Ampliar ícones*.
- **A pílula da música não muda mais de tamanho** quando a letra ou a música muda. O que não cabe rola ou é cortado, como antes.

### Melhorado

- **Largura da pílula à escolha**, em *Configurações → Pílula e painel → Música*: *Pequeno*, *Normal* ou *Grande*. Ainda dá para puxar a borda dela na barra.

## KJH Clean 0.5.69

### Corrigido

- **O desenho do som não vira mais um traço reto.** Alguns fones e placas de som não deixam nenhum programa ver o volume do que está tocando. Nesses casos, o desenho agora faz
  um movimento próprio enquanto a música toca.
- **Com as animações do Windows desligadas, ou no modo leve,** o desenho continua parado, mas mostra a forma escolhida: barras, barras finas, onda ou pontos.
- Nenhum som é gravado nem enviado.

## KJH Clean 0.5.68

### Melhorado

- **A pílula mostra só música.** Filmes, séries e vídeos no navegador, como Netflix e YouTube, não aparecem mais nela. O Spotify, os outros players e as músicas ouvidas no
  navegador, como no YouTube Music, continuam.
- **Se um vídeo e uma música estiverem abertos juntos**, a pílula fica com a música.
- No navegador, música é o que informa um álbum. Um site que não informa fica de fora; nesse caso, escolha *Tudo*.

### Novo

- **Mostrar o que está tocando**, em *Configurações → Pílula e painel → Música*: *Música*, como vem agora, só o *Spotify*, ou *Tudo*, como era antes.
- Nada é gravado nem enviado.

## KJH Clean 0.5.67

### Novo

- **Mais letra na pílula.** Com *Mostrar só a letra na pílula*, o verso que está sendo cantado fica em cima, na cor da capa, e o próximo aparece embaixo, no lugar do nome da
  música. Um verso comprido usa as duas linhas, e a pílula fica um pouco mais larga. Vem desligado. Para ligar: *Configurações → Pílula e painel → Letras de música*, e
  depois a opção logo abaixo.
- Quando a música não tem letra, voltam o nome e o artista. O painel da música continua mostrando os dois. Nada a mais é enviado: a letra é a mesma que já era baixada.

## KJH Clean 0.5.66

### Corrigido

- **O clima não diz mais "Chuva" com sol lá fora.** O painel mostrava a pior previsão para o momento, mesmo com quase nenhuma chance de chuva. Agora o céu de agora vem do que o
  aeroporto mais próximo está vendo, até 30 km da sua cidade. Sem aeroporto por perto, vale a previsão da hora.
- **O ícone de cada dia combina com a chance de chuva.** Com menos de 10% de chance, ele mostra como a maior parte do dia deve ficar.
- **O que é enviado:** além do Open-Meteo, o clima agora consulta o aviationweather.gov, do governo dos Estados Unidos, sem conta e sem chave. Ele recebe só a região aproximada da
  cidade que você escolheu, um quadrado de uns 90 km. Sem cidade escolhida, nada é enviado.

## KJH Clean 0.5.65

### Corrigido

- **O desenho do som não fica mais parado em alguns fones.** Em certos aparelhos, o som da música quase não aparece no medidor geral do Windows, e o desenho ao lado da
  música virava um traço reto. Nesses casos ele agora acompanha o volume do programa que está tocando. Se você trocar de fone ou de alto-falante no meio da música, o desenho
  vai junto. Nenhum som é gravado.

### Novo

- **Botão para ligar o mudo do TeamSpeak.** Em *Configurações → Ilhas*, depois que o TeamSpeak dá a permissão, *Enviar* manda o botão do KJH Clean para ele 5 segundos depois.
  É o tempo de voltar ao TeamSpeak e deixá-lo esperando a tecla. Os passos agora usam os nomes que aparecem lá: *Combinações de teclas → Microfone → Alternar*.

## KJH Clean 0.5.64

### Novo

- **Temperaturas no PC em anéis.** Clique na ilha para ver, em um painel só, o uso e a temperatura de cada peça e todos os discos. No alto dele, escolha o que
  os anéis da barra mostram: *Uso*, como até agora, ou *Temperatura*. O que não tem temperatura continua em porcentagem.
- **Bateria dos fones MCHOSE** com receptor 2.4 GHz: V9, V9 PRO, V9 Turbo, S9, G9 e X9. Ainda não testamos com um fone de verdade; se o seu não aparecer, conte
  o modelo.
- **Temperatura do processador com o Core Temp.** Ler essa temperatura exige um driver, e o KJH Clean não instala nenhum. Se você já usa o Core Temp, ela aparece
  enquanto ele estiver aberto.

### Melhorado

- **A ilha de temperatura mostra o processador e a placa de vídeo**, e não mais o disco. O resto aparece ao clicar.

### Corrigido

- **Mais discos mostram a temperatura.** Alguns SSDs não respondiam ao Windows do jeito comum, e agora são lidos de outra forma. Cada um aparece com a sua letra.
  Nos SSDs SATA isso ainda não foi testado. Discos que giram ficam de fora, porque perguntar poderia acordá-los.
- Tudo é lido no seu PC, sem administrador. Nada é gravado nem enviado.

## KJH Clean 0.5.63

### Novo

- **Trocar a senha mestra.** Com o cofre aberto, clique nos três pontinhos ao lado do cadeado. A senha atual é pedida antes.
- **Cópia de segurança do cofre.** No mesmo lugar, *Salvar uma cópia* grava um arquivo criptografado onde você quiser, como em um pen drive. Ele só abre com a senha mestra do dia
  em que foi feito.
- **Trazer o cofre de volta.** Em um PC sem cofre, ou depois de formatar, escolha *Já tenho uma cópia* na tela de criar. Um cofre que já existe nunca é substituído.

## KJH Clean 0.5.62

### Novo

- **Editar o que está no cofre.** Abra uma senha e clique em *Editar* para trocar o nome, o usuário ou a senha.
- **Sugerir uma senha forte.** Ao adicionar ou editar, um botão cria uma senha de 20 caracteres, sorteada pelo Windows e sem letras que se confundem, como l e 1.
- **Pesquisar no cofre.** Com cinco senhas ou mais, é só abrir o cofre e digitar parte do site ou do usuário. <kbd>Enter</kbd> abre a primeira.

## KJH Clean 0.5.61

### Novo

- **Cofre de senhas.** Guarde o site, o usuário e a senha em um lugar só seu, sem depender de outro programa e sem internet. Tudo fica criptografado neste PC e só abre com a
  sua senha mestra. Vem desligado: coloque a ilha *Senhas* na barra em *Configurações → Ilhas*.
- **Copiar sem deixar rastro.** A senha copiada não entra no histórico do KJH Clean nem no do Windows e sai da área de transferência em 30 segundos.
- **Tranca sozinho** depois de 5 minutos sem uso, quando a tela apaga e quando o Windows é bloqueado. No *Modo apresentação*, nada do cofre aparece.

### Importante

- **Não esqueça a senha mestra.** Ela não fica salva em lugar nenhum, então ninguém consegue recuperar o cofre sem ela.
- Com o cofre aberto, um vírus que já esteja no PC ainda poderia ler as senhas.

## KJH Clean 0.5.60

### Novo

- **Responda um e-mail no próprio painel.** Embaixo da mensagem aberta há uma linha para escrever, que sempre mostra o endereço para onde a resposta vai. <kbd>Enter</kbd> ou o
  botão envia, e a resposta fica na mesma conversa e nos enviados do Gmail.
- É só texto, em uma linha. Para anexos ou uma mensagem longa, use *Abrir no Gmail*. Em mensagens de endereços que não aceitam resposta, a linha não aparece.
- O programa só se conecta para enviar na hora em que você manda, então nada fica mais pesado.

## KJH Clean 0.5.59

### Novo

- **Aviso de e-mail novo.** Quem escreveu e o assunto aparecem ao lado do relógio, e um clique abre a mensagem no painel. Vem desligado: ligue em *Configurações → Contas e
  serviços → E-mail → Avisar quando chegar e-mail*.
- O que o Gmail separa como promoção ou rede social não avisa. *Não perturbe*, o foco e o *Modo apresentação* também seguram os avisos, e uma mensagem com código de login
  continua mostrando só o código.

## KJH Clean 0.5.58

### Novo

- **Leia o e-mail sem sair da barra.** Clicar em uma mensagem da ilha *E-mail* abre o texto dela ali mesmo, com o endereço de quem enviou e os nomes dos arquivos anexados.
  *Voltar* ou <kbd>Esc</kbd> leva de volta à lista, e *Abrir no Gmail* abre a conversa no navegador.
- As imagens nunca são carregadas, então quem enviou não fica sabendo que você leu.

### Mudou

- **A mensagem que você abre no painel é marcada como lida**, como em qualquer programa de e-mail. É a única coisa que o programa muda na sua caixa: ele continua sem apagar
  nem enviar nada, e procurar códigos ou mostrar a lista não marca nada.

## KJH Clean 0.5.57

### Novo

- **Configurações do Windows no botão Iniciar.** O menu do botão direito no botão Iniciar agora tem um atalho para elas.
- **As configurações dizem em que passo está o mudo do TeamSpeak.** Em *Configurações → Ilhas*, embaixo de *Mudo dentro do TeamSpeak*, aparece se o TeamSpeak está fechado,
  se falta ligar o *Remote Apps*, se o pedido espera a sua permissão, se ela já foi dada ou se foi recusada.

### Mudou

- **O desenho *Onda* ficou mais alto.** Ao lado da música, na pílula, as duas linhas ficavam quase retas em muitas músicas, e mal dava para ver que o desenho tinha mudado.
  Agora elas balançam mais. Os outros desenhos continuam iguais.

## KJH Clean 0.5.56

### Novo

- **Seu e-mail na barra.** A ilha nova *E-mail* mostra um envelope e quantas mensagens faltam ler. Um clique abre a caixa de entrada, com remetente, assunto e hora
  das 50 mensagens mais novas. Clicar em uma delas abre a conversa no Gmail, no navegador.
- Vem desligada. Ao conectar uma conta em *Configurações → Contas e serviços → E-mail*, a ilha aparece sozinha. Quem já tinha uma conta conectada liga em *Mostrar na
  barra*, na mesma página, sem conectar de novo. Os códigos de login continuam funcionando com ou sem ela.
- A lista fica só na memória e nunca é salva. O programa continua sem apagar, enviar ou marcar nada como lido, e no *Modo apresentação* a lista fica escondida.

## KJH Clean 0.5.55

### Corrigido

- **O pedido do KJH Clean chega ao TeamSpeak.** Com *Mudo dentro do TeamSpeak* ligado, ele só pedia a permissão durante uma chamada com o microfone aberto, e em alguns PCs
  o pedido nunca aparecia. Agora ele chega alguns segundos depois de abrir o TeamSpeak. Os passos nas *Configurações → Ilhas* também ficaram mais claros.
- **A ilha *Chamada* continua na barra com o microfone mudo no TeamSpeak**, depois de você aceitar o pedido.

### Mudou

- **Saiu a opção *Pontas* do alinhamento da barra.** Quem usava passa para o centro, e o resto das configurações continua igual.

## KJH Clean 0.5.54

### Novo

- **Arrume o Iniciar em blocos com o mouse.** O lápis no rodapé do Iniciar abre o modo de arrumar:
  - **Mudar de lugar**: arraste um bloco até outro. Os demais se ajeitam enquanto você arrasta, e só vale quando você solta.
  - **Mudar o tamanho**: puxe o canto de baixo do bloco. Cada um tem um tamanho mínimo, para nada ficar cortado.
  - **Tirar e adicionar**: o *x* tira um bloco, e os que faltam ficam em botões logo abaixo.
  - **Desfazer**: o botão ou <kbd>Ctrl</kbd> + <kbd>Z</kbd> voltam um passo de cada vez, até você fechar o Iniciar.
- *Pronto* ou <kbd>Esc</kbd> terminam. Enquanto você arruma, um clique não abre nada por engano.

## KJH Clean 0.5.53

### Novo

- **Modelos prontos para o Iniciar em blocos.** Em *Configurações → Iniciar e pesquisa → Blocos*, quatro miniaturas mostram como o Iniciar fica. Um clique arruma tudo:
  - **Padrão**: fixados, calendário, música, tarefas e recentes.
  - **Trabalho**: fixados, calendário, recentes, tarefas, notificações e pastas do Windows.
  - **Música**: a música em destaque, com o volume de cada aplicativo, os fixados e as pastas.
  - **Completo**: todos os blocos de uma vez.
- Depois de escolher um modelo, você ainda pode ligar e desligar cada bloco logo abaixo.

## KJH Clean 0.5.52

### Novo

- **Três blocos novos para o Iniciar em blocos**, em *Configurações → Iniciar e pesquisa → Blocos*. Todos vêm desligados:
  - **Volume**: o volume do PC e o de cada aplicativo que está tocando, cada um com seu botão de mudo.
  - **Notificações**: as últimas que chegaram. Clique para abrir, dispense uma por uma ou limpe todas.
  - **Pastas do Windows**: Área de Trabalho, Downloads, Documentos, Imagens, Música e Vídeos a um clique, onde quer que você as tenha colocado.
- Quando algo não cabe em um bloco, um número no canto diz quanto falta e abre a lista inteira.

## KJH Clean 0.5.51

### Novo

- **Iniciar em blocos.** Com a tecla <kbd>Win</kbd> ou o botão Iniciar, os fixados, o calendário, a música, as tarefas e os arquivos recentes aparecem lado a lado, em um painel só.
  Vem desligado. Para ligar: *Configurações → Iniciar e pesquisa → Iniciar em blocos*. Ali também dá para escolher quais blocos aparecem.
- No calendário, clique em um dia para ver o que está marcado e adicionar compromissos. As tarefas podem ser escritas e marcadas ali mesmo, e a música tem os
  botões de sempre.
- A pesquisa continua igual: é só começar a digitar. Durante uma apresentação, as tarefas e os arquivos recentes ficam ocultos nos blocos.

## KJH Clean 0.5.50

### Novo

- **Pastas no Iniciar.** Arraste um fixado até o meio de outro e solte: os dois viram uma pasta, como no celular. Clique nela para abrir, escreva em cima para
  mudar o nome e volte com a seta ou com <kbd>Esc</kbd>. O botão direito tem *Renomear*, *Desfazer a pasta* e, em um aplicativo da pasta, *Tirar da pasta*.
- **Fixados na ordem que você quiser.** Arraste um fixado para o espaço entre dois outros. Uma linha mostra onde ele vai ficar. Dentro de uma pasta também.
- As pastas do Iniciar são separadas das pastas da barra.

### Melhorado

- **Os arquivos recentes mostram há quanto tempo foram usados**, como *5 min* ou *2 h*.

## KJH Clean 0.5.49

### Novo

- **Escolha o desenho do som.** Ao lado da música, na pílula, podem dançar as barras de sempre, *barras finas*, uma *onda* ou *pontos*. Para trocar:
  *Configurações → Pílula e painel → Música*. Quem não mexer continua com as barras.
- **PC em anéis.** Uma ilha nova mostra processador, placa de vídeo, memória e disco em quatro anéis, lado a lado. Um clique abre os quatro maiores, e um
  clique em processador, memória ou disco mostra os detalhes.
- O uso da placa de vídeo é o mesmo número do Gerenciador de Tarefas. Se o seu PC não informar, aparece um traço.
- A ilha vem desligada, e desligada não mede nada. Para ligar: *Configurações → Ilhas* e arraste *PC em anéis* para a barra. Tudo é lido no seu PC, e nada é
  gravado nem enviado.

## KJH Clean 0.5.48

### Novo

- **Juntar e separar ilhas.** Arraste uma ilha até o meio de outra, espere ela mudar de cor e solte: as duas ficam no mesmo vidro. Para separar, puxe uma
  delas para o lado. O botão direito na ilha também tem *Juntar com* e *Separar das outras*. Vale no estilo *Ilhas*, e nada vem junto de fábrica.
- **Mudo dentro do TeamSpeak.** O microfone da ilha *Chamada* pode mutar o próprio TeamSpeak, e assim os outros veem que você está mudo. Vem desligado: ligue em
  *Configurações → Ilhas*, onde estão os três passos para fazer uma vez. Precisa do TeamSpeak 5 ou mais novo. Se ele não responder, o microfone é
  desligado pelo Windows, como antes.

### Corrigido

- **A ilha *Chamada* mostra a chamada que começou por último.** O TeamSpeak segura o microfone o tempo todo e escondia a chamada do Discord. Quando a do
  Discord acaba, a ilha volta para o TeamSpeak. Um microfone que você desligou em uma chamada continua desligado enquanto a outra aparece.
- **O Gmail não é mais abandonado por um erro passageiro.** Com conexões demais na conta, o Google recusa por um tempo, e o programa entendia como senha
  errada. Agora ele tenta de novo sozinho.

## KJH Clean 0.5.47

### Novo

- **Ver a senha.** Um olho no fim do campo mostra ou esconde a senha do e-mail e a do Wi-Fi. Ela começa sempre escondida.
- **Contador da senha de app.** Ao conectar o Gmail, a tela mostra quantas das 16 letras você já digitou. Se a senha estiver errada, ela fica no campo para
  você corrigir.

### Melhorado

- **Configurações mais simples.** A lista tem 11 páginas em vez de 15. Clima, agendas, e-mail e limites de IA agora ficam juntos em *Contas e serviços*, e a
  página *Windows* passou para *Geral*.
- **O que quase ninguém muda ficou em *Mais opções***, no fim de cada página. A pesquisa continua achando tudo.
- **Visual em linhas finas**, como o do painel rápido.
- **Saíram as opções que só voltavam ao jeito de antes:** tudo em um menu só, cartão com a capa, notificações perto do relógio, rolar títulos longos e mostrar
  todos os aplicativos no Iniciar. Essas melhorias agora valem para todos.
- *Mostrar novas* também saiu, porque *Não perturbe* faz o mesmo. Se ela estava desligada, *Não perturbe* fica ligado no lugar. O resto das suas configurações
  continua igual.

## KJH Clean 0.5.46

### Corrigido

- **A chamada aparece na barra.** A ilha *Chamada* dependia de uma lista do Windows que, em alguns PCs, para de ser atualizada, e por isso nunca aparecia.
  Agora ela olha direto quem está com o microfone aberto no misturador de som. O tempo conta a partir de quando a chamada é percebida.
- **O mouse aparece por cima dos jogos.** Com um jogo aberto, a tecla Windows abria o menu, mas o mouse continuava escondido até um clique na barra. Agora
  ele aparece na hora, e um clique fora do menu volta ao jogo.
- **O aviso de microfone ou câmera em uso** não fica mais aceso por causa de registros antigos que o Windows esqueceu de fechar.

### Melhorado

- **Bateria por marca, sem lista de modelos.** A bateria dos aparelhos agora lê também os fones HyperX sem fio que conversam como o Cloud III Wireless e os
  mouses com receptor CompX, usado por Pulsar, ATK, VXE, Kysona e outras. Os mouses Logitech que só informavam a voltagem agora mostram a porcentagem.
- Ainda não testado com aparelhos de verdade. Se algum faltar, conte o modelo.

## KJH Clean 0.5.45

### Novo

- **Vidro líquido.** A barra fica transparente no meio, e a borda dobra o papel de parede como uma lente grossa, com um reflexo de luz no contorno. Era o que
  faltava dos estilos inspirados no PuwBar.
- Vem desligado. Para ligar: *Configurações → Aparência → Cores → Fundo → Líquido*. Vale só para a barra: os painéis continuam desfocados, para dar para ler.
- A borda usa a imagem do papel de parede, então uma janela que passe por trás da barra aparece no meio do vidro, mas não na dobra. Nada da tela é capturado.
- Ligado, usa de 2 a 3 MB a mais de memória que o Cristal.

## KJH Clean 0.5.44

### Novo

- **Baterias em anéis.** A ilha da bateria dos aparelhos agora mostra até três anéis, cada um com o desenho do aparelho e quanto falta, e um "+1" quando há
  mais. Um clique abre todos, com o nome de cada um.
- Além dos aparelhos Bluetooth, entram a bateria do notebook, os controles de Xbox, os aparelhos com receptor USB da Logitech e os de qualquer marca que
  informem a bateria do jeito padrão. Os outros com receptor próprio, como muitos da HyperX e da MCHOSE, ainda ficam de fora.
- Os da Logitech e os de receptor USB ainda não foram testados com aparelhos de verdade. Se algum faltar ou mostrar um número errado, conte para nós com o
  modelo exato.
- A ilha continua desligada de fábrica, e desligada não lê nada. Para ligar: *Configurações → Ilhas* e arraste a bateria dos aparelhos para a barra. Tudo é
  lido no seu PC. Nada é gravado nem enviado, e o que você digita nunca é lido.

### Corrigido

- **A lista de quem mais usa memória e processador soma cada aplicativo por inteiro**, como o Gerenciador de Tarefas. As janelas internas do WhatsApp contam
  no WhatsApp e as da Steam contam na Steam, em vez de aparecerem soltas como "msedgewebview2" e "steamwebhelper". Os jogos continuam separados da Steam.

## KJH Clean 0.5.43

### Novo

- **Capa em movimento.** Com a capa como fundo do cartão da música, ela pode se aproximar e se afastar bem devagar. Vem desligada. Para ligar:
  *Configurações → Pílula e painel → Capa como fundo* e, logo abaixo, *Capa em movimento*. Ela fica parada quando as animações estão desligadas.

### Melhorado

- **O volume do cartão da música muda só o som do player**, como no mixer do Windows. O som do PC, dos jogos e das chamadas fica como está. Vale para o
  Spotify e para qualquer outro player que esteja tocando. O botão de silenciar também cala só o player.
- Enquanto o player ainda não tocou nada, a linha do volume fica apagada, porque o Windows ainda não tem o som dele para mudar.

## KJH Clean 0.5.42

### Novo

- **Pesquisa nas configurações.** Escreva no campo que fica no alto da lista de páginas, como "barra", "som" ou "escuro", e as opções de todas as páginas
  aparecem juntas, prontas para mudar ali mesmo. Dá para começar a escrever direto, ou usar <kbd>Ctrl</kbd>+<kbd>F</kbd>. Acentos e maiúsculas não importam.
- O que você pesquisa não é gravado nem enviado.
- **Botão de minimizar nas configurações**, ao lado do X. Ao abrir de novo, elas voltam na mesma página e com a mesma pesquisa.
- **Downloads na barra.** Uma ilha com um anel que se enche mostra quanto já chegou e a velocidade. Clique nela para ver cada arquivo com nome, tamanho e
  de onde vem; clique em um arquivo para abrir a pasta dele. Ela só aparece enquanto algo está sendo baixado.
- Funciona com Chrome, Edge, Brave, Vivaldi, Opera e com a Steam. No Firefox aparecem o tamanho e a velocidade, mas não a porcentagem, porque ele não
  informa o tamanho final. Torrents ainda não aparecem.
- Vem desligada, e desligada não lê nada. Para ligar: *Configurações → Ilhas* e arraste *Downloads* para a barra.
- Tudo é lido no seu PC, sem abrir o histórico do navegador. Nada é gravado nem enviado, e no modo apresentação os nomes ficam escondidos.
- **As notificações aparecem perto do relógio.** Cada uma sobe em um cartão próprio, com o ícone grande, o nome do aplicativo e o texto, e some sozinha. A
  pílula continua livre para a música e o timer.
- **Botões na notificação.** Aparecem os botões do próprio aplicativo, como *Marcar como lida*, quando ele deixa outro programa usá-los. *Responder* abre a
  conversa no aplicativo. Sem botões próprios, aparece *Abrir*.
- **Tempo que falta e contador.** Um anel em volta do X mostra quanto falta para ela sumir, e o tempo não acaba com o mouse em cima. Ao lado, um contador
  mostra quantas notificações há daquele aplicativo.
- Para voltar ao de antes: *Configurações → Notificações → Onde → Na pílula*.
- Tudo é lido no seu PC, na lista que o Windows já guarda. Nada é gravado nem enviado.
- **Mais telas do Windows na pesquisa.** Procure por "notificação", "câmera", "tela de bloqueio", "VPN" ou "modo avião", por exemplo, e a tela certa das
  Configurações do Windows aparece para abrir. Singular e plural dão no mesmo.

### Melhorado

- **As configurações não fecham mais com um clique fora.** Elas ficam na tela até você minimizar ou fechar. Se abrir o Iniciar ou outro painel, elas dão lugar
  a ele e voltam depois.

## KJH Clean 0.5.41

### Novo

- **Iniciar do seu jeito.** O Iniciar abre no meio da dock, logo acima do botão, e mostra os aplicativos que você tinha fixado no Iniciar do Windows, na mesma
  ordem. A lista com todos os aplicativos fica a um clique, e as ferramentas do Windows saíram dela.
- **Temperatura do hardware.** Uma ilha mostra a peça mais quente, e um clique abre todas: placa de vídeo, SSD e, quando o PC informa, o sensor da placa-mãe.
  O processador não aparece porque ler a temperatura dele exige um driver, e o KJH Clean não instala nenhum.
- **Bateria dos aparelhos.** Outra ilha mostra o fone, mouse ou teclado Bluetooth com menos carga, e um clique abre todos. Aparelhos com receptor USB próprio
  não informam a bateria ao Windows e ficam de fora.
- As duas ilhas vêm desligadas, e desligadas não leem nada. Para ligar: *Configurações → Barra → Comportamento*, ou arraste a ilha em *Configurações → Ilhas*.
- **Widgets em qualquer lugar da tela.** Arraste um widget (memória, disco, clima, bateria e outros) para fora da barra e ele fica onde você soltar. Puxe a
  lateral dele para aumentar ou diminuir. Para prender de novo, arraste de volta ou use *Devolver para a barra* no botão direito. Vem desligado, em
  *Configurações → Barra → Widgets em qualquer lugar da tela*.
- **Dock sempre no centro.** Em *Configurações → Barra → Manter a dock sempre no centro*, os aplicativos ficam no meio da tela, sem que as outras ilhas empurrem.
  Vem desligado.

### Melhorado

- **Destaque menor ao passar o mouse.** A sombra e a área que recebe o clique ficaram menores nos aplicativos e nas ilhas. Sobra um espaço vazio entre os ícones
  para clicar com o botão direito e abrir as configurações.

### Corrigido

- **Memória ao vivo.** A lista de programas mostrava a memória reservada, que quase não muda. Agora mostra a que está em uso, a mesma conta do Gerenciador de
  Tarefas. No Windows anterior ao 22H2 a conta continua a antiga.
- **Um disco lento não trava mais os números.** Os discos agora são lidos à parte, a cada 10 segundos, e a memória e o processador não esperam por eles.

## KJH Clean 0.5.40

### Novo

- **Escolha o estilo do painel rápido.** Em *Configurações → Pílula e painel*, uma miniatura de cada estilo mostra como ele fica no seu PC. Um clique troca.
- **Blocos**, novo: volume e brilho em blocos largos, com números grandes. O bloco inteiro é o controle.
- **Formas**, novo: Wi-Fi e Bluetooth em peças de cor cheia, volume e brilho em colunas que sobem e botões redondos só com o ícone. O nome aparece ao parar
  o mouse.
- **Linhas** continua sendo o de fábrica, e o **Antigo**, de até a 0.5.38, agora está na mesma lista.

## KJH Clean 0.5.39

### Novo

- **Um menu só.** Itens copiados, tarefas, notificações e calendário agora abrem ao lado do Wi-Fi, do som e do brilho, ao clicar na hora. Clicar na pílula
  leva ao mesmo menu, e a música continua no cartão dela.
- **Mais enxuto.** O calendário vem recolhido, e a linha do timer só aparece quando há um timer rodando.
- **Painel rápido redesenhado**, em linhas finas, para combinar com o resto da barra.
- Tudo já vem ligado. Para voltar ao que era, vá em *Configurações → Pílula e painel → O que a pílula abre*: desligue *Tudo em um menu só* ou ligue
  *Configurações rápidas como antes*.
- Em telas estreitas os dois painéis continuam separados.

## KJH Clean 0.5.38

### Novo

- **Chamada na barra.** Durante uma chamada no Discord, TeamSpeak, Mumble ou Zoom, uma ilha mostra o aplicativo e há quanto tempo ele usa o microfone. Um
  botão desliga o microfone, outro desliga o som, e um clique no resto da ilha abre o aplicativo.
- Vem desligada. Para usar, coloque a ilha *Chamada* na barra em *Configurações → Ilhas*. Ela só aparece durante a chamada.
- O botão desliga o microfone no Windows, só para aquele aplicativo. Por isso, **o Discord e o TeamSpeak não mostram o ícone de mudo** para os outros:
  eles apenas deixam de ouvir você.
- Quando a chamada termina ou o KJH Clean fecha, o som e o microfone voltam. Nada é gravado, ouvido nem enviado, e o programa não entra na sua conta.

## KJH Clean 0.5.37

### Novo

- **Cartão da música.** Clicar na música da barra abre a capa grande, com a posição, os botões, o volume e a saída de som. Ordem aleatória e repetir aparecem
  quando o player oferece.
- Já vem ligado. Para voltar ao painel de antes, desligue em *Configurações → Pílula e painel → Cartão com a capa*.
- **Capa como fundo.** A capa pode ocupar o cartão inteiro, atrás dos botões. Vem desligado, no mesmo lugar.
- **Reflexo dos ícones.** Cada ícone da barra ganha uma cópia espelhada embaixo dele, que vai sumindo, como em uma mesa de vidro. O reflexo acompanha o
  ícone quando ele cresce com o mouse ou pula ao abrir.
- Vem desligado. Para ligar: *Configurações → Barra → Reflexo dos ícones*. Funciona com a barra embaixo ou em cima, em qualquer estilo; no estilo *Sem fundo*
  ele aparece mais.
- O reflexo usa a mesma imagem do ícone, sem guardar uma segunda cópia na memória.

## KJH Clean 0.5.36

### Novo

- **Códigos de login direto do seu e-mail.** Conecte o Gmail em *Configurações → E-mail*. Quando chega um código, ele aparece na barra com o botão de copiar,
  mesmo com o navegador fechado.
- Vem desligado: sem uma conta conectada, nada é aberto nem consultado.
- **A senha fica no cofre do Windows**, só neste PC. O programa aceita apenas a *senha de app* do Google, de 16 letras, e recusa a senha da sua conta. Remover a
  conta, ou desinstalar o programa, apaga a senha.
- Ele só olha as mensagens novas da caixa de entrada, procura o código e as esquece. Não apaga, não envia e não marca nada como lido. A conversa é direta
  com o Google, criptografada.

## KJH Clean 0.5.35

### Novo

- **Volume de um aplicativo com a roda do mouse.** Gire a roda sobre um aplicativo da barra que está tocando: só o som dele muda, e a pílula mostra o ícone e
  o volume dele.
- Vem desligado. Para ligar: *Configurações → Barra → Volume de um aplicativo com a roda do mouse*.

### Melhorado

- **Mais códigos de login reconhecidos.** Agora também os do Steam Guard, com cinco caracteres, os que vêm como PIN e os de mensagens que só pedem para
  confirmar, como "Use 482913 para confirmar". Números de pedidos e entregas continuam de fora.
- Tudo é lido no seu PC, na notificação que o Windows já mostra. Nada é gravado nem enviado.

## KJH Clean 0.5.34

### Novo

- **Vidro Cristal.** A barra mostra o que está atrás dela sem desfocar, com um toque de cor e uma borda fina.
- **Vidro Fosco liso.** O mesmo desfoque de sempre, sem borda e sem sombra.
- Os dois valem só para a barra: os painéis continuam desfocados, para dar para ler. Para trocar, *Configurações → Aparência → Cores → Fundo*, que virou um
  menu. Se a transparência do Windows ou o modo leve pedirem um fundo sólido, ele continua sólido.
- **Barra separada nas pontas.** Em *Configurações → Barra → Alinhamento*, escolha *Pontas*: a pílula fica no meio, o que vem antes dela vai para uma ponta da
  tela e o que vem depois vai para a outra. No estilo *Faixa*, cada grupo ganha o seu próprio vidro. As outras opções juntam tudo de novo.
- De fábrica nada muda: o fundo continua *Ao vivo* e as ilhas continuam juntas no centro.

## KJH Clean 0.5.33

### Novo

- **Clima mais fácil de ler.** Os ícones do tempo agora são desenhados pelo próprio programa: nítidos em qualquer tamanho e com cores que
  aparecem no tema claro e no escuro. A neblina, que virava um quadrado claro, agora parece neblina. Valem no painel e na barra.
- **Cores conforme a temperatura.** A faixa de cada dia vai do azul do frio ao vermelho do calor, em tons mais suaves. A mesma temperatura tem sempre a mesma
  cor.
- **Chance de chuva em cada dia.** Aparece ao lado do ícone, a partir de 10%, como já era nas horas. A de hoje conta só as horas que faltam.
- **Onde a temperatura está agora.** Um ponto na faixa de hoje mostra onde ela está entre a mínima e a máxima do dia.
- Nada novo é pedido à internet: tudo sai da mesma previsão de antes.

## KJH Clean 0.5.32

### Corrigido

- **A barra fica inteira com o Iniciar aberto.** Com muitos aplicativos na barra, a parte deles não cabia ao lado do Iniciar e sumia toda, dentro e fora
  dos jogos. Agora ela encolhe: aparecem os que cabem, e os outros ficam no botão *Mais aplicativos*.
- **O Iniciar abre espaço para as outras ilhas.** Ele se afasta um pouco para o lado quando isso basta para nenhuma sumir. Vale também para os outros painéis
  que saem da pílula e para as configurações rápidas.

## KJH Clean 0.5.31

### Novo

- **Formato Linha.** Uma linha brilhante corre de ponta a ponta na borda da tela, sobe um pouco sob o aplicativo em uso e se enche enquanto um timer ou o
  foco corre. Um sombreado atrás da barra mantém as palavras legíveis. Funciona nos quatro lados da tela e usa a sua cor de destaque.
- De fábrica nada muda: a barra continua em ilhas. Para trocar, *Configurações → Aparência → Formato → Estilo da barra*.
- **A escolha do estilo virou um menu**, com todos os formatos em uma lista, para caberem os próximos.

## KJH Clean 0.5.30

### Corrigido

- **O nome da conta do Windows não aparece mais.** Antes, sem um nome escolhido, a saudação e o Iniciar mostravam o nome da conta. Agora vêm sem nome, e o
  programa nem lê mais o nome da conta para isso.
- **O Iniciar respeita o nome que você escolheu** em *Configurações → Geral → Como chamar você*. Antes ele mostrava o do Windows mesmo assim.

## KJH Clean 0.5.29

### Novo

- **Um painel só para a aparência.** Temas, cores, formato e animações agora ficam juntos em *Configurações → Aparência*, em quatro abas curtas. A página *Temas*
  virou a primeira aba, e o estilo, os cantos e a espessura da barra saíram da página *Barra*, que ganhou um atalho para eles.
- **Desfazer e refazer.** Dois botões no topo do painel, ou Ctrl+Z e Ctrl+Y, voltam e repetem até quarenta mudanças de aparência. Um arraste no controle
  deslizante conta como uma mudança só.
- Desfazer mexe apenas na aparência: ilhas, atalhos, contas e o resto ficam como estão. A lista de mudanças vive na memória e some quando o programa fecha.

## KJH Clean 0.5.28

### Novo

- **Sete temas com fundo colorido.** Preto puro, Café, Ameixa, Papel, Menta, Pêssego e Rosa, em *Configurações → Temas*.
- **Cor do vidro.** Em *Configurações → Aparência*, logo abaixo da cor de destaque, escolha a cor da barra e dos painéis. Ela é ajustada sozinha para o texto
  continuar legível, no tema claro e no escuro, e vai junto quando você salva o tema em um arquivo.
- **Miniatura fiel.** A prévia de cada tema agora mostra a barra no seu estilo, com os seus cantos e a sua espessura.
- De fábrica nada muda: a cor do vidro vem na automática, igual a antes.

## KJH Clean 0.5.27

### Novo

- **Estilo da barra.** Além das ilhas soltas, a barra agora pode ser uma faixa única, ficar sem fundo ou ser clássica, de ponta a ponta como a do Windows.
  Os painéis e as notificações continuam com o vidro deles em qualquer estilo.
- **Cantos.** Redondos, suaves ou retos, na barra e nos painéis.
- **Espessura.** Um controle deixa a barra mais fina ou mais grossa. Os ícones acompanham, e as janelas maximizadas param no lugar certo.
- Tudo em *Configurações → Barra → Formato*. De fábrica nada muda: a barra continua como era até você escolher.

## KJH Clean 0.5.26

### Novo

- **Luz no vidro que segue o mouse.** Um brilho suave aparece embaixo do ponteiro, e a borda do vidro acende perto dele. Vale para as ilhas, os painéis e as
  configurações, no tema claro e no escuro.
- Vem desligada. Para ligar: *Configurações → Aparência → Luz que segue o mouse*. Desligada, no modo leve ou sem as animações do Windows, ela nem é criada.
- A luz só existe no vidro que está embaixo do mouse. Os testes comparam o consumo com ela ligada e desligada a cada versão.

## KJH Clean 0.5.25

### Novo

- **Editor visual de ilhas.** Em *Configurações → Ilhas*, cada ilha é um bloco. Arraste para a barra, para fora dela ou para outra posição; um traço mostra
  onde vai cair, e Esc desiste. A barra de verdade muda na hora.
- Um clique em uma ilha mostra os botões para mover, mudar o tamanho e remover, sem precisar arrastar.
- **Desfazer** volta até vinte mudanças. Com uma barra diferente nos outros monitores, um seletor escolhe qual delas arrumar.

## KJH Clean 0.5.24

### Novo

- **Galeria de temas.** Em *Configurações → Temas* há nove prontos, cada um com uma prévia. Um clique usa o tema, e dá para voltar à aparência que você tinha.
- **Temas para compartilhar.** Salve a sua aparência com um nome e guarde como arquivo `.kjhtheme` para passar a alguém. Quem recebe abre em *Abrir um tema*.
- Um tema muda só a aparência. O arquivo não leva nenhum dado seu e não consegue mexer em mais nada.

## KJH Clean 0.5.23

### Novo

- **Atalhos do seu jeito.** Em *Configurações → Atalhos*, clique em um atalho e aperte as teclas que preferir, com Win ou com Ctrl e Alt. Dá para trocar os
  da pesquisa, das configurações rápidas, da bandeja e do que você copiou, e criar para o painel principal, as tarefas e as configurações.
- Ele avisa quando as teclas já estão em uso ou são do Windows, e um botão restaura os originais.

## KJH Clean 0.5.22

### Novo

- **Recuperação de travamentos.** Se a barra congelar sem fechar, o KJH Clean percebe em cerca de meio minuto, encerra a parte travada e abre de novo
  sozinho. Se ela congelar logo depois de abrir, fica a barra do Windows, em vez de tentar em círculos.

## KJH Clean 0.5.21

### Mudou

- Dentro de um jogo em tela cheia, a tecla Windows agora abre o Iniciar do KJH Clean, e não mais o do Windows. A barra vem junto, e as duas coisas
  somem quando você volta ao jogo.
- Durante o jogo, o KJH Clean só responde à tecla Windows e aos atalhos com ela. Quem preferir deixar o teclado todo com o jogo pode desligar
  *Tecla Windows nos jogos* em Configurações → Windows.

## KJH Clean 0.5.20

### Corrigido

- Apertar a tecla Windows dentro de um jogo em tela cheia agora mostra a barra junto com o Iniciar, como no Windows. Ela pode ser clicada, e some
  quando você volta ao jogo. Durante o jogo, o teclado continua todo com ele.

## KJH Clean 0.5.19

### Mais leve

- Ver se chegou notificação era o que mais gastava processador com o KJH Clean parado. Agora ele só pede a lista ao Windows quando algo mudou nela.
- Com música tocando, as barrinhas do som não fazem mais o programa refazer trabalho que não tem a ver com elas.
- Barrinhas que quase não mudaram de altura não são redesenhadas.

## KJH Clean 0.5.18

### Melhorado

- A letra da música troca de verso no instante em que ele é cantado. Antes a barra conferia uma vez por segundo, e cada verso podia chegar até um
  segundo atrasado.
- A letra continua no lugar certo depois de pausar, continuar ou pular um trecho.

## KJH Clean 0.5.17

### Corrigido

- A atualização automática podia se instalar logo depois de ligar o PC, com tudo ainda abrindo: a barra piscava em todos os monitores e o computador
  engasgava. Agora ela espera o KJH Clean estar aberto há 10 minutos, além dos 2 minutos sem você mexer no PC.
- A barra do Windows não pisca mais atrás do KJH Clean quando o próprio Windows tenta mostrá-la: durante uma atualização ou ao ligar um monitor,
  por exemplo. Se uma atualização falhar, ela volta.

## KJH Clean 0.5.16

### Novo

- *Apresentação*, nas configurações rápidas e em *Configurações → Privacidade*: para quando outras pessoas veem a sua tela. Esconde notificações,
  códigos, itens copiados, tarefas, nomes de compromissos, arquivos recentes e os títulos e prévias das janelas. Um ícone na barra lembra que está
  ligada, e nada é apagado: ao desligar, tudo volta.

  Vale para o que o KJH Clean mostra. Os avisos do próprio Windows são desligados nas configurações dele, e os aplicativos abertos continuam visíveis.

## KJH Clean 0.5.15

### Novo

- *Experimentar sem salvar*, na tela de boas-vindas e em *Configurações → Sobre*: abre ao lado da barra do Windows, com o seu visual, e esquece tudo ao
  fechar. O que você copia não é guardado, e nada muda no Windows. Se gostar do resultado, um botão mantém as configurações.

### Corrigido

- `kjh-clean --try` usava os dados de verdade: guardava o que era copiado e salvava as mudanças. Agora usa uma pasta temporária, apagada ao fechar.

## KJH Clean 0.5.14

### Melhor

- Alt+Tab com muitas janelas abertas: em vez de prévias minúsculas, elas ficam em páginas, com o número da página embaixo. Tab e as setas passam de
  uma para a outra.

### Corrigido

- Levar a barra para outro lado da tela podia trocar a ordem das ilhas pelo caminho. Agora a ordem fica como estava, também quando você desiste.
- Uma versão nova já baixada ainda podia se instalar sozinha depois de você trocar para *Só avisar* ou *Desativado*. Agora vale a última escolha.

## KJH Clean 0.5.13

### Novo

- Pare o mouse por 2 segundos na música, na pílula da barra, e aparecem os botões de voltar, pausar e pular. O tempo muda (1, 2 ou 3 segundos) ou
  desliga em *Configurações → Pílula e painel → Botões da música*.

### Melhor

- Configurações mais leves: o que é do Windows e o clima ganharam páginas próprias, tudo da pílula ficou em um lugar só e as listas longas, como a
  das ilhas, agora têm duas colunas.

## KJH Clean 0.5.12

### Novo

- Leve a barra para outro lado da tela só com o mouse: puxe uma ilha para longe da barra, até em cima, embaixo, à esquerda ou à direita. O lugar
  novo aparece marcado antes de você soltar. A opção em *Configurações → Barra* continua lá.

## KJH Clean 0.5.11

### Melhor

- Os idiomas ficam em uma linha só, em *Configurações → Geral → Idioma*, com um menu para escolher.

## KJH Clean 0.5.10

### Novo

- Diminua quase qualquer ilha direto na barra: puxe a borda dela para dentro e ela mostra só o principal; puxe para fora e o resto volta. A do
  relógio, por exemplo, esconde primeiro a data e depois o clima e o idioma do teclado.

### Corrigido

- O Wallpaper Engine podia fechar sozinho quando o KJH Clean abria ou se atualizava. O programa não manda mais para ele o aviso de barra nova. Se
  o ícone dele não aparecer na bandeja da barra, abra o Wallpaper Engine de novo.

## KJH Clean 0.5.9

### Novo

- O idioma do teclado aparece na barra (*PT*, *EN*…) quando o Windows tem mais de um. Um clique passa para o próximo. Dá para tirar em
  *Configurações → Barra*.
- A janela de Configurações pode ser arrastada: segure em qualquer parte vazia dela, como o topo, e leve para onde quiser.
- Russo, o oitavo idioma.

### Melhor

- *Limpar todas as notificações* fica no começo da lista e também no menu do botão direito da barra.
- As letras KJH aparecem no ícone em todos os tamanhos e também dentro do programa.

## KJH Clean 0.5.7

### Novo

- A barra também pode ficar na esquerda ou na direita da tela, em *Configurações → Barra → Lugar na tela*. As ilhas ficam uma embaixo da outra,
  e avisos, códigos e capturas se abrem para dentro da tela.

## KJH Clean 0.5.6

### Novo

- Sete idiomas: português, inglês, espanhol, francês, japonês, chinês simplificado e chinês tradicional. No automático, segue o idioma do
  Windows; dá para trocar na hora em *Configurações → Geral → Idioma*.

### Melhor

- A letra da música na barra usa a cor da capa do álbum, igual à do painel.
- Configurações mais fáceis de achar: a página *Barra* ficou curta, as ilhas ganharam a página *Ilhas*, e o botão Iniciar e o brilho foram para
  *Geral*.

## KJH Clean 0.5.5

### Novo

- Iniciar sem mostrar a barra antiga, em *Configurações → Geral*: o Windows já entra com esta barra. Vem desligado, porque pode deixar a
  inicialização mais lenta.
- Modo leve em *Configurações → Aparência*: desliga animações, desfoque e sombras de uma vez e mede o PC com menos frequência. Ao desligar, tudo
  volta como você tinha deixado.
- Desinstalar também pelo próprio programa, em *Configurações → Sobre*.

### Melhor

- Ícone novo do KJH Clean, no instalador, no menu Iniciar e na lista de aplicativos do Windows.

### Corrigido

- Uma linha fina que aparecia cortando um item da lista, nas configurações e em outras telas que rolam.

## KJH Clean 0.5.4

### Novo

- Atualização automática: o programa consulta o GitHub e instala a versão nova quando você está longe do PC. Em *Configurações → Sobre* dá para
  procurar na hora, só avisar ou desligar.
- Clique bem no final da barra, no canto da tela, para mostrar a área de trabalho. Outro clique traz as janelas de volta.
- Cada monitor do seu jeito: em *Configurações → Barra*, ligue "Barra diferente nos outros monitores" e escolha as ilhas, ou arraste lá mesmo.
- Puxe a borda da pílula do meio para deixá-la mais larga ou estreita. Puxar a borda dos aplicativos muda o espaço entre eles.
- Botão Iniciar do seu jeito: o original, igual ao do Windows ou uma imagem sua (PNG, ICO, JPG…). Fica em *Configurações → Barra*, ou no
  clique direito do botão.
- Ilha de clima na barra: minimalista, avançada ou só com o que você escolher. Fica em *Configurações → Clima e contas*.
- Relógio com segundos: ligue em *Configurações → Geral*.
- Alt+Tab: arraste a prévia de uma janela para fora e solte onde quiser, também em outro monitor.
- Clique direito em uma ilha para tirá-la da barra na hora.
- Clicar em qualquer lugar do cartão da música abre o programa que está tocando, como o Spotify.

### Melhor

- A barra some quando um vídeo ocupa a tela inteira, também quando o navegador estava maximizado, e some na hora. Quem preferir que ela fique por
  cima pode mudar em *Configurações → Barra → Sumir em tela cheia*.
- Alt+Tab e prévias da barra: Spotify, Discord, Claude, navegadores e parecidos não aparecem mais vazios quando estão cobertos por outra janela.
- Todas as ilhas podem ser arrastadas pela barra, inclusive a pílula do meio, e também por uma parte vazia.
- Configurações: ao passar o mouse, o cartão inteiro acende, em vez de uma caixa menor dentro dele.
- O controle de brilho aparece só em notebooks, porque muitos monitores não obedecem. Dá para mudar em *Configurações → Barra*.
- Aplicativos cujo atalho aponta para o ícone, como o TeamSpeak, não aparecem mais duas vezes.

## KJH Clean 0.5.3

### Novo

- Instalar ficou simples: baixe o `KJH-Clean-Instalar.exe` e abra. Para atualizar, é só abrir o da versão nova.

### Melhor

- Alt+Tab e barra: janelas minimizadas também mostram a prévia, e o ícone aparece quando o Windows não tem uma.
- Aplicativos que apareciam duas vezes na barra, um fixado e outro aberto, agora são um só (o TeamSpeak, por exemplo).
- Se algo interromper a instalação, a versão que já estava instalada continua inteira.
- O Windows não pergunta de novo se o programa é confiável a cada vez que ele abre.
- Cada versão é testada em um Windows de verdade do GitHub antes de ir para a página de downloads: antivírus, instalação, Alt+Tab, travamentos e a volta
  da barra do Windows.

## KJH Clean 0.5.2

Uma versão só de segurança: nada muda no visual nem no jeito de usar.

### Segurança

- Outro programa não consegue mais mandar o KJH Clean fechar ou aparecer com uma mensagem forjada. Os pedidos entre cópias passam por um canal
  que só aceita o seu usuário.
- Textos, imagens e listas de arquivos copiados são conferidos antes de serem lidos, e têm limite de tamanho.
- Imagens defeituosas ou que mentem o próprio tamanho são recusadas antes de ocupar memória.
- A internet é usada só com `https://`, também depois de um redirecionamento. Endereços da rede local são recusados, e respostas têm limite de tamanho e de tempo.
- Um arquivo de dados danificado é sempre guardado como `.bad`, sem apagar a cópia anterior, e o motivo aparece em `avisos.txt`.
- As verificações automáticas procuram falhas conhecidas nas dependências, senhas esquecidas e erros no código.

### Pode mudar para você

- Calendários e widgets em endereços da rede local (`https://192.168…`, `localhost`, Tailscale) deixam de carregar.
- Imagens copiadas com mais de 100 milhões de pontos não entram no histórico.
- Para fechar esta versão pela linha de comando, use o `--quit` dela mesma, e não o de uma versão anterior.

## KJH Clean 0.5.1

### Corrigido

- Se o Windows interromper o arraste de um aplicativo, ele não vai mais parar em uma pasta sem querer.
- Se as telas mudarem durante o arraste, nenhum ícone fica destacado para sempre.
- Textos cortados em Notificações e no timer, e o painel de widgets próprios sem espaço quando vazio.

### Melhor

- Novos testes: milhares de combinações de pastas e de ilhas, e textos quebrados em português.
- Documentação toda em português, com imagens novas.

## KJH Clean 0.5.0

### Novo

- Pastas na barra: solte um aplicativo sobre outro. Dá para renomear, tirar aplicativos arrastando e desfazer a pasta.
- Ilhas novas: bandeja do sistema, próximo compromisso, tarefas, foco, relógio mundial, volume e bateria.
- Sombras, espaçamento e alinhamento da barra podem ser escolhidos nas configurações.
- Letras de música sincronizadas, aviso de aparelho Bluetooth conectado e widgets em JSON (PR 11 do Smooth).
- Tudo em português do Brasil: textos, números, datas e o que você digita na pesquisa e na agenda.

### Segurança

- O atualizador automático foi removido.
- Tarefas, compromissos, textos copiados e tempo de tela são criptografados com a proteção de dados do Windows.
- Códigos de login nunca vão para o disco, e o que foi copiado expira.
- A desinstalação e a integração com o Claude Code não abrem mais terminais escondidos.
- Ler os limites do Codex e do T3 Code agora vem desligado.

### Corrigido

- A sombra de uma ilha não escurece mais a vizinha, e os espaços internos são iguais dos dois lados.
- A barra volta sempre que o mouse encosta na borda, também com programas que desenham a própria barra de título (PR 48 do Smooth).
- Sobreposições transparentes não contam mais como tela cheia (PR 49).
- Trocar de aba não faz o painel piscar (PR 41), e o destaque dos ícones ampliados sumiu (PR 53).
- O Iniciar percebe na hora o que foi instalado ou removido (PR 54).
- Aparelhos Bluetooth já conectados não são anunciados ao abrir o programa.
- Dois widgets com o mesmo nome mostram cada um o seu valor.

# Histórico do Smooth

O que segue é o histórico do projeto original, traduzido.

## Smooth, depois da 0.4.1

- Letras sincronizadas opcionais na pílula e no player, do LRCLIB. Desligadas por padrão.
- Um aparelho Bluetooth recém-conectado aparece na pílula com a bateria.
- Widgets em JSON: até doze valores de arquivos ou endereços HTTPS, em uma ilha e um painel próprios.
- A pesquisa entende `focus 25` e conversões como `10 km to miles`.

## Smooth 0.4.1

### Corrigido

- Janelas maximizadas terminam onde a barra começa. Antes a barra cobria a borda delas.
- Programas fixados como Steam e Proton VPN voltaram a ter ícone e a abrir com um clique.
- Ícones de programas em segundo plano continuam na lista. Alguns sumiam depois de um momento.
- Janelas de programas executados como administrador voltam ao clicar nelas na barra.
- Os fixados mantêm a ordem da barra do Windows, mesmo com alguns já abertos.
- O programa não fecha mais logo ao iniciar em algumas versões do Windows quando há notificações.
- A barra não espera mais a resposta da barra do Windows, o que podia travá-la.
- Compromissos mensais mostram todas as datas, e "segunda terça-feira" ou "último dia útil" são entendidos.

### Melhor

- Win+B vai para os ícones em segundo plano. As setas andam entre eles, e Shift+F10 ou a tecla de menu abre o menu.

Agradecimentos do projeto original a sakazux, sh-ayu, pyrosensei, pabloescobar-reborn, sivasaiboggu e MortezaFp.

## Smooth 0.4.0

### Novo

- Win+V abre o que você copiou: textos, links, cores, arquivos e imagens. Digite para pesquisar; Enter cola onde você estava. Dá para fixar itens.
- Uma captura de tela voa para a pílula e espera alguns segundos. Arraste-a para um chat ou pasta, ou aponte para ver de perto e desenhar nela.
- Tudo na lista pode ser arrastado para qualquer programa.

### Melhor

- A barra não aparece mais sobre um jogo ou vídeo em tela cheia quando o mouse chega à borda.

## Smooth 0.3.1

- Um programa aberto pelo Iniciar, pela pesquisa ou pela barra recebe o teclado na hora.

## Smooth 0.3.0

- O menu de um aplicativo abre o local do arquivo e, no Iniciar, também desinstala depois de perguntar.
- Menus sobre um painel são foscos, e o texto de baixo não aparece mais através deles.

## Smooth 0.2.0

- Primeira versão para baixar, com atualizador próprio (removido no KJH Clean).
- Janelas podem ser movidas arrastando a miniatura para fora da barra, até para outra tela.
- Os agentes do T3 Code podem avisar na pílula. Desligado por padrão.
- Aplicativos encontrados na pesquisa podem ser fixados no Iniciar.
- O Alt+Tab organiza melhor as janelas, a barra oculta volta mais rápido e os limites de IA ocupam menos espaço.
