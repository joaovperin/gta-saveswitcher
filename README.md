# GTA VI SaveSwitcher

Aplicativo desktop nativo para Windows (**`GTA VI SaveSwitcher.exe`**, ~1.5 MB standalone em Rust + WebView2) para gerenciar perfis e saves de **GTA VI**, sem abrir navegador, sem terminal preto e sem dependências externas.

## Como usar

Basta executar (e fixar na Barra de Tarefas ou criar atalho na Área de Trabalho se quiser):
```
C:\projects\gta6-saveswitcher\GTA VI SaveSwitcher.exe
```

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

Dá pra adicionar pelo link do GitHub, de uma pasta, de um .zip ou do que já está numa build. Com o repositório apontado, o YAGL avisa ao abrir quando sai versão nova e atualiza a biblioteca e as builds de uma vez. Um mod modificado só recebe o aviso.

## Lançar uma versão

```bash
node scripts/versao.mjs 1.0.18
```

Isso troca o número em `package.json`, `native/Cargo.toml` e `native/Cargo.lock`. Faça o commit e o merge na `main`: o GitHub Actions (`.github/workflows/release.yml`) testa, compila e publica a release com o `YAGL.exe`. Um merge sem número novo não publica nada.

O YAGL instalado procura versão nova ao abrir, confere o SHA-256 do download, guarda o exe atual como `YAGL.anterior.exe` e abre de novo. A consulta ao GitHub é sem login, então o repositório das releases (`REPO` em `native/src/app_update.rs`) precisa ser público.

## Licença

[GPL v3](LICENSE). Pode usar, modificar e distribuir; quem distribuir uma versão modificada precisa liberar o código dela com a mesma licença.
