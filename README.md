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

## Versionamento (Releases)

A versão atual do SaveSwitcher fica sincronizada em `package.json`, `native/Cargo.toml` e no fallback da interface (`public/index.html`). A cada nova release, incremente o último dígito (**patch**, ex.: `1.0.6` → `1.0.7`).
