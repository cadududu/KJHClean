# Segurança

## Como relatar uma falha

Não abra uma *issue* pública com os detalhes. Use **Security → Report a vulnerability** neste repositório, se a opção estiver disponível. Se não estiver, abra uma *issue*
dizendo apenas que encontrou uma falha, sem explicar como explorá-la.

Ajuda muito informar a versão (`kjh-clean --version`), a versão do Windows (`winver`) e o passo a passo.

## O que o programa faz para proteger você

- Não pede administrador, não instala serviço e não injeta nada em outros programas.
- Não tem telemetria, conta nem atualizador automático.
- Carrega bibliotecas somente da pasta do sistema, para que ninguém coloque uma falsa ao lado do programa.
- Criptografa tarefas, compromissos, textos copiados e tempo de tela para o seu usuário do Windows.
- Nunca grava códigos de login no disco.

## O que ele não consegue proteger

- Um vírus que já rode com o seu usuário lê o que você consegue ler.
- Imagens copiadas e configurações ficam em arquivos comuns.
- O executável não tem assinatura digital. Baixe ou compile somente a partir deste repositório.
