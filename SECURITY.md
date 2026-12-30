# Segurança

## Como relatar uma falha

Não abra uma *issue* pública com os detalhes. Use **Security → Report a vulnerability** neste repositório, se a opção estiver disponível. Se não estiver, abra uma *issue*
dizendo apenas que encontrou uma falha, sem explicar como explorá-la.

Ajuda muito informar a versão (`kjh-clean --version`), a versão do Windows (`winver`) e o passo a passo.

## O que o programa faz para proteger você

- Não pede administrador, não instala serviço e não injeta nada em outros programas.
- Não tem telemetria nem conta.
- As atualizações vêm só das versões publicadas neste repositório, por `https://`, e o arquivo só é aberto se o SHA-256 for o que foi publicado com ele.
  Isso protege contra arquivos trocados ou incompletos no caminho, mas não se alguém tomar a conta do GitHub que publica. Quem preferir pode desligar
  em *Configurações → Sobre*.
- Carrega bibliotecas somente da pasta do sistema, para que ninguém coloque uma falsa ao lado do programa.
- Criptografa tarefas, compromissos, textos copiados e tempo de tela para o seu usuário do Windows.
- Nunca grava códigos de login no disco.
- Tranca o cofre de senhas com AES-256-GCM e uma chave feita só da sua senha mestra, que nunca é gravada.
- Confere o que vem de fora antes de usar: o que foi copiado, imagens, arquivos, respostas da internet e ícones da bandeja.
- Usa somente `https://` e não acessa endereços da rede local a pedido de um calendário ou widget.
- Só aceita pedidos de outra cópia aberta pelo mesmo usuário e com a mesma confiança do Windows.

A cada envio, o GitHub procura falhas conhecidas nas dependências (`cargo audit` e `cargo deny`), senhas esquecidas (Gitleaks) e erros no código (Clippy e CodeQL).

## O que ele não consegue proteger

- Um vírus que já rode com o seu usuário lê o que você consegue ler, e pode fechar o programa. Isso inclui as senhas do cofre enquanto ele está aberto.
- O cofre de uma senha mestra fraca ou esquecida: a fraca pode ser adivinhada por quem copiar o arquivo, e a esquecida ninguém recupera.
- Imagens copiadas e configurações ficam em arquivos comuns.
- O executável não tem assinatura digital. Baixe ou compile somente a partir deste repositório.
