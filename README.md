# YAGL

Yet Another GTA VI Launcher: um launcher para Windows (Rust + WebView2, um `.exe` só) que organiza perfis, saves, builds e mods de **GTA VI**. O YAGL não inclui nem baixa o jogo.

## Como usar

1. Baixe o `YAGL.exe` na página de releases e abra. Não tem instalador.
2. Em **Builds**, aponte a pasta do jogo que você já tem.
3. Em **Jogar**, crie um perfil a partir do seu save ou comece um vazio.

A página de apresentação fica em `docs/`, pronta para o GitHub Pages.

## Onde os dados ficam salvos

Tudo fica organizado no seu `%APPDATA%`:
```
%APPDATA%\GTAVISaveSwitcher\
├── config.json          # Caminhos do jogo, launcher e preferências
├── profiles\<id>\save\  # Arquivos de save de cada perfil
├── backups\<id>\save\   # Backups automáticos e manuais
└── logs\app.log         # Histórico completo de operações e erros
```

## Recursos

- **🔗 Link Simbólico / Junction NTFS (Padrão):** conecta a pasta de saves do jogo direto ao perfil ativo no `%APPDATA%` sem precisar de permissão de Administrador e sem ficar copiando arquivos a cada Play. Detecta se o jogo substituir o link por uma pasta real e sempre pede confirmação antes de mexer em arquivos existentes.
- **📦 Modo Cópia Segura com Validação de Timestamp:** alternativa com pasta staging + verificação de integridade + rollback automático + janela de confirmação ao detectar mudanças de timestamp na pasta do jogo.
- **🛡️ Backups automáticos e restauração:** backups antes de trocar/jogar/excluir/restaurar, com restauração para perfil original, novo perfil ou pasta do jogo.
- **🎮 Proteção contra jogo aberto:** detecta `larp.exe`, `game_scarlett_master.exe`, `gta6.exe` e o executável do launcher antes de trocar saves.
- **⚠️ Mensagens de erro claras:** diagnósticos em português com causa provável, sugestão de solução e aba de logs.

## Recompilar do código-fonte

```bash
cargo build --release --manifest-path native/Cargo.toml
```

## Mods

A aba **Mods** guarda cada mod uma vez só. Cada perfil liga os seus, e cada mod diz em quais builds pode entrar.

Dá pra adicionar pelo link do repositório (GitHub, GitLab ou qualquer site com Gitea ou Forgejo), de uma pasta, de um .zip ou do que já está numa build. Com o repositório apontado, o YAGL avisa ao abrir quando sai versão nova e atualiza a biblioteca e as builds de uma vez. Um mod modificado só recebe o aviso.

O download só vale se vier do próprio repositório, por HTTPS. No GitHub o SHA-256 é obrigatório; nos outros sites ele é conferido quando o projeto publica um `SHA256SUMS`.

Mods com scripts do VISE (`.luau`, com ou sem `.asi`) vão pras pastas `plugins` e `scripts` do VISE que a build usa.

Em **Catálogo** aparecem os mods publicados no GitHub e em sites de mods, lidos na hora. Em **Fontes** dá pra desligar, tirar e cadastrar outras: `github.com/topics/assunto`, um catálogo em JSON, um feed RSS/Atom ou um sitemap. O YAGL respeita o `robots.txt`, e um site que não dá pra ler vira um atalho pro navegador.

## Builds

Cada build pode ter um repositório (nos mesmos sites), que dá pra trocar em **Editar**. Se a build informa o dela (`recomplauncher.json` ou `version.json`), o YAGL usa esse. Ele compara com a versão da build (`version.json`, `BUILD.txt` ou as propriedades do exe) e avisa quando sai outra, com o link da página. Trocar os arquivos da build fica com você.

## Lançar uma versão

```bash
node scripts/versao.mjs 1.0.18
```

Isso troca o número em `package.json`, `native/Cargo.toml` e `native/Cargo.lock`. Faça o commit e o merge na `main`: o GitHub Actions (`.github/workflows/release.yml`) testa, compila e publica a release com o `YAGL.exe`. Um merge sem número novo não publica nada.

O YAGL instalado procura versão nova ao abrir, confere o SHA-256 do download, guarda o exe atual como `YAGL.anterior.exe` e abre de novo. A consulta ao GitHub é sem login, então o repositório das releases (`REPO` em `native/src/app_update.rs`) precisa ser público.

## Licença

[GPL v3](LICENSE). Pode usar, modificar e distribuir; quem distribuir uma versão modificada precisa liberar o código dela com a mesma licença.
