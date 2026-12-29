<h1 align="center">KJH Clean</h1>
<p align="center"><b>Uma barra de tarefas nova para o Windows 11: ilhas de vidro, pastas de aplicativos, widgets e oito idiomas.</b></p>

<p align="center">
  <a href="https://github.com/cadududu/KJHClean/actions/workflows/verificacao.yml"><img src="https://github.com/cadududu/KJHClean/actions/workflows/verificacao.yml/badge.svg" alt="Situação dos testes"></a>
  <img src="https://img.shields.io/badge/Windows-11-4c8dff" alt="Windows 11">
  <img src="https://img.shields.io/badge/idiomas-8-3fbf7f" alt="Oito idiomas: português, inglês, espanhol, francês, japonês, chinês simplificado, chinês tradicional e russo">
  <a href="LICENSE"><img src="https://img.shields.io/badge/licença-GPL_3.0-b0688c" alt="Licença GPL 3.0"></a>
</p>

> [!NOTE]
> **Este projeto é baseado no [Smooth](https://github.com/fursonek/smooth)**, de **fursonek** e colaboradores. A ideia, o desenho e a maior parte do código
> são deles. O KJH Clean é uma versão modificada e independente, sem vínculo com os autores originais. Veja os [créditos](#créditos).

<p align="center"><img src="docs/images/capa.png" width="100%" alt="KJH Clean: configurações rápidas, Iniciar, uma pasta de aplicativos e o clima acima da barra"></p>

<p align="center">
  <a href="https://github.com/cadududu/KJHClean/releases/latest/download/KJH-Clean-Instalar.exe"><img src="https://img.shields.io/badge/Baixar_para_Windows_11-4c8dff?style=for-the-badge" alt="Baixar para Windows 11"></a>
</p>

<p align="center">
  <a href="#instalar">Instalar</a> ·
  <a href="#o-que-muda-em-relação-ao-smooth">Novidades</a> ·
  <a href="#telas">Telas</a> ·
  <a href="#como-usar">Como usar</a> ·
  <a href="#privacidade-e-segurança">Segurança</a> ·
  <a href="#compilar">Compilar</a> ·
  <a href="docs/COMO-FUNCIONA.md">Como funciona</a>
</p>

O KJH Clean é uma versão modificada do **[Smooth](https://github.com/fursonek/smooth)**, criado por fursonek e colaboradores
e distribuído sob a GPL 3.0. Ele substitui a barra de tarefas, o menu Iniciar, o Alt+Tab e as configurações rápidas.
É um único programa nativo, escrito em Rust: sem navegador embutido, sem serviço em segundo plano e sem conta.

## Instalar

1. Baixe o **[KJH-Clean-Instalar.exe](https://github.com/cadududu/KJHClean/releases/latest/download/KJH-Clean-Instalar.exe)**.
2. Abra o arquivo. Ele se instala e a barra nova já aparece. Não precisa de administrador.

O programa ainda não tem assinatura digital, então o Windows pode avisar na primeira vez: clique em **Mais informações → Executar assim mesmo**.

- **Atualizar**: acontece sozinho, quando você está longe do PC. Em *Configurações → Sobre* dá para só avisar ou desligar. Se preferir, baixe
  a versão nova e abra. Suas configurações continuam.
- **Remover**: *Configurações do Windows → Aplicativos → Aplicativos instalados → KJH Clean → Desinstalar*. A barra do Windows volta.

> **Ainda é uma versão inicial.** Use `kjh-clean --try` para experimentar ao lado da barra normal do Windows: nada é salvo e, ao
> fechar, tudo é esquecido. Também dá para começar por *Experimentar sem salvar*, na tela de boas-vindas ou em *Configurações → Sobre*.

## O que muda em relação ao Smooth

- **Oito idiomas**: português do Brasil, inglês, espanhol, francês, japonês, chinês simplificado, chinês tradicional e russo. No automático,
  segue o Windows; para trocar, *Configurações → Geral → Idioma*. As traduções foram feitas com ajuda de IA: se algo soar estranho, avise.
- **Entende o que você digita**, em português e em inglês: `timer 10`, `15% de 80`, `10 km em milhas`, `dentista amanhã às 15h`.
- **Idioma do teclado na barra**, para quem usa mais de um: um clique troca.
- **O formato que você preferir**: ilhas soltas, faixa única, sem fundo, clássica, de ponta a ponta, ou uma linha brilhante que se enche com o timer. Os cantos e a espessura também são seus.
- **Vidro do seu jeito**: ao vivo, papel de parede, sólido, fosco liso ou cristal, em *Configurações → Aparência → Cores → Fundo*.
- **Vidro com luz**: um brilho suave acompanha o mouse no vidro e na borda. Vem desligado; ligue em *Configurações → Aparência*.
- **Ilhas do tamanho que você quiser**: puxe a borda de uma ilha na própria barra para mostrar mais ou menos.
- **Música sem abrir nada**: pare o mouse na música da barra para voltar, pausar ou pular.
- **Volume de um aplicativo só**: gire a roda do mouse sobre ele na barra. Vem desligado; ligue em *Configurações → Barra*.
- **Códigos de login do seu e-mail**: conecte o Gmail e o código aparece na barra, pronto para copiar. Vem desligado; ligue em *Configurações → E-mail*.
- **Modo apresentação**: um clique nas configurações rápidas esconde notificações, itens copiados e prévias enquanto você mostra a tela.
- **Barra em qualquer lado da tela**: embaixo, em cima, na esquerda ou na direita.
- **Pastas na barra**: arraste um aplicativo sobre outro e segure um instante, como no celular. Clique para abrir, digite para renomear
  e arraste para fora para tirar.
- **Bandeja do sistema na barra**: os ícones dos programas em segundo plano, com o clique direito de cada um.
- **Mais widgets**: próximo compromisso, tarefas, foco, relógio mundial, volume e bateria.
- **Mais personalização**: sombras (desativadas, suaves ou fortes), espaçamento (compacto, normal ou amplo) e alinhamento
  (esquerda, centro, direita ou separada nas pontas).
- **Sombras e espaços refeitos**: a sombra de uma ilha não escurece mais a vizinha.
- **Mais segurança**: dados locais criptografados e nenhum terminal aberto escondido.
- **Correções**: a barra que sumia e não voltava, painéis que piscavam e o Iniciar que não percebia aplicativos instalados ou removidos.

A lista completa está em [CHANGELOG.md](CHANGELOG.md).

## Telas

| Painel principal | Pasta de aplicativos | Relógio mundial |
|:-:|:-:|:-:|
| <img src="docs/images/inicio.png" width="270" alt="Painel principal com música, foco, itens copiados e agenda"> | <img src="docs/images/pasta.png" width="270" alt="Uma pasta de aplicativos aberta"> | <img src="docs/images/relogio.png" width="270" alt="Cidades do relógio mundial"> |

| Estilos da barra |
|:-:|
| <img src="docs/images/estilos.png" alt="A barra em ilhas, em faixa, sem fundo, clássica, mais grossa e em linha"> |

| Galeria de temas |
|:-:|
| <img src="docs/images/temas.png" width="640" alt="Galeria de temas, cada um com uma prévia da barra"> |

| Editor de ilhas |
|:-:|
| <img src="docs/images/ilhas.png" width="640" alt="Editor de ilhas, com um bloco para cada ilha"> |

| Tema escuro | Tema claro |
|:-:|:-:|
| <img src="docs/images/ajustes-escuro.png" alt="Configurações de aparência no tema escuro"> | <img src="docs/images/ajustes-claro.png" alt="Configurações da barra no tema claro"> |

<sub>Imagens geradas pelo próprio programa, com dados inventados.</sub>

## Como usar

Nada disto é necessário no dia a dia. É para quem prefere o terminal, com o `kjh-clean.exe` compilado ou o que foi instalado em
`%LOCALAPPDATA%\Programs\KJH Clean`:

```
kjh-clean.exe --try        abre ao lado da barra do Windows, sem pegar atalhos nem salvar nada
kjh-clean.exe              substitui a barra do Windows
kjh-clean.exe --install    copia para os seus programas e cria um atalho
kjh-clean.exe --quit       fecha
kjh-clean.exe --restore    devolve a barra do Windows, se algo der errado
kjh-clean.exe --uninstall  remove
```

| Teclas | |
|---|---|
| <kbd>Win</kbd> | Iniciar e pesquisa |
| <kbd>Win</kbd>+<kbd>1</kbd>…<kbd>9</kbd> | o aplicativo ou a pasta naquela posição |
| <kbd>Win</kbd>+<kbd>A</kbd> | configurações rápidas |
| <kbd>Win</kbd>+<kbd>B</kbd> | ícones da bandeja |
| <kbd>Win</kbd>+<kbd>V</kbd> | o que você copiou |
| <kbd>Alt</kbd>+<kbd>Tab</kbd> | janelas abertas |

As combinações com <kbd>A</kbd>, <kbd>B</kbd>, <kbd>S</kbd> e <kbd>V</kbd> podem ser trocadas em *Configurações → Atalhos*, onde também dá para criar outras.

Em *Configurações → Aparência* ficam os temas, as cores, o formato da barra e as animações, com desfazer (<kbd>Ctrl</kbd>+<kbd>Z</kbd>) e refazer (<kbd>Ctrl</kbd>+<kbd>Y</kbd>). São dezesseis temas prontos. A sua aparência pode ser salva como arquivo `.kjhtheme` e passada a outra pessoa.

Em *Configurações → Ilhas* um editor mostra cada ilha como um bloco: arraste para a barra, para fora dela ou para outra posição. Também dá para arrastar na própria barra.

## A barra do Windows sempre volta

O estado da barra é gravado **antes** de ela ser escondida. Um segundo processo, bem pequeno, espera o principal: se ele fechar, der
erro ou for encerrado, esse processo devolve a barra do Windows. Se a barra congelar sem fechar, ele percebe
em cerca de meio minuto, encerra a parte travada e abre o programa de novo. Nenhum arquivo do sistema é alterado, nada é injetado em outros programas
e não é preciso ser administrador.

## Privacidade e segurança

Não há telemetria nem conta. O programa só usa a internet para isto:

| | |
|---|---|
| Atualizações | pergunta ao GitHub, a cada seis horas, qual é a versão mais nova (dá para desligar) |
| Clima | a cidade que você digitou e as coordenadas dela, para o [Open-Meteo](https://open-meteo.com) |
| Letras de música | título, artista e duração, para o [LRCLIB](https://lrclib.net) |
| E-mail | só se você conectar uma conta: o endereço e a senha de app, direto para o Gmail (`imap.gmail.com`), para procurar códigos nas mensagens novas |
| GitHub | a página pública de contribuições do usuário que você informar |
| Calendários, limites de IA e widgets próprios | os endereços `https://` que você adicionar |

Tarefas, compromissos, textos copiados e tempo de tela ficam em `%LOCALAPPDATA%\KJH Clean`, criptografados para o seu usuário do
Windows. Códigos de login nunca são gravados, e o que você copiou é esquecido depois de 7 dias (dá para mudar).

A senha de app do e-mail fica no Gerenciador de Credenciais do Windows, só neste PC. As mensagens são lidas na memória e esquecidas.

O que essa proteção **não** cobre:

- um vírus que já esteja rodando com o seu usuário consegue ler o que você consegue ler, inclusive a senha de app do e-mail;
- as **imagens** copiadas e as configurações ficam em arquivos comuns, sem criptografia;
- o executável não tem assinatura digital, então o Windows pode avisar na primeira vez.

Encontrou uma falha? Veja [SECURITY.md](SECURITY.md).

## Compilar

São necessários o [Rust](https://rustup.rs) e as ferramentas C++ do Visual Studio.

```
cargo build --release -p smooth-shell
```

O programa fica em `target\release\kjh-clean.exe`. O funcionamento interno está em [docs/COMO-FUNCIONA.md](docs/COMO-FUNCIONA.md), e as regras para contribuir em [CONTRIBUTING.md](CONTRIBUTING.md).

## Créditos

- **Projeto original:** [Smooth](https://github.com/fursonek/smooth), criado por [fursonek](https://github.com/fursonek) e
  [colaboradores](https://github.com/fursonek/smooth/graphs/contributors). Se você gostou do KJH Clean, conheça o projeto deles e deixe uma estrela lá.
- **O que foi modificado:** a tradução, as correções e os recursos listados em [Mudanças](CHANGELOG.md), por
  [cadududu](https://github.com/cadududu), desde dezembro de 2026. O histórico do Git mantém a autoria de quem escreveu cada parte.
- **Uso de IA:** as modificações desta versão foram feitas com a ajuda do Claude, da Anthropic. Os commits feitos assim trazem essa informação.
- **Problemas nesta versão** devem ser relatados [aqui](https://github.com/cadududu/KJHClean/issues), não no projeto original.

## Licença

Software livre sob a [GNU GPL, versão 3](LICENSE), como o projeto original. Baseado no [Smooth](https://github.com/fursonek/smooth),
© seus colaboradores, modificado em dezembro de 2026. As partes `motion`, `shapes` e `compose` também podem ser usadas sob MIT ou Apache 2.0.
Dados de clima do [Open-Meteo](https://open-meteo.com), CC BY 4.0.

Projeto independente, sem ligação com a Microsoft. Windows é uma marca da Microsoft.
