'use strict';

const fs = require('fs');
const path = require('path');

const MAX_LOG_SIZE_BYTES = 2 * 1024 * 1024; // 2 MB

class Logger {
  constructor(logDir) {
    this.logDir = logDir;
    this.logFile = path.join(logDir, 'app.log');
    this.ensureDir();
  }

  ensureDir() {
    try {
      fs.mkdirSync(this.logDir, { recursive: true });
    } catch {
      // Ignora erro de criação aqui; será reportado quando tentar gravar
    }
  }

  rotateIfNeeded() {
    try {
      if (fs.existsSync(this.logFile)) {
        const stat = fs.statSync(this.logFile);
        if (stat.size >= MAX_LOG_SIZE_BYTES) {
          const prevFile = path.join(this.logDir, 'app.prev.log');
          if (fs.existsSync(prevFile)) {
            fs.unlinkSync(prevFile);
          }
          fs.renameSync(this.logFile, prevFile);
        }
      }
    } catch {
      // Falha na rotação não deve travar o app
    }
  }

  write(level, event, message, meta = null) {
    const entry = {
      timestamp: new Date().toISOString(),
      level,
      event,
      message,
      ...(meta ? { meta } : {})
    };
    const line = JSON.stringify(entry) + '\n';
    try {
      this.ensureDir();
      this.rotateIfNeeded();
      fs.appendFileSync(this.logFile, line, 'utf8');
    } catch {
      // Fallback para console se não conseguir gravar no disco
      console.error('[LOGGER FALLBACK]', line);
    }
    return entry;
  }

  info(event, message, meta = null) {
    return this.write('INFO', event, message, meta);
  }

  warn(event, message, meta = null) {
    return this.write('WARN', event, message, meta);
  }

  error(event, message, meta = null) {
    return this.write('ERROR', event, message, meta);
  }

  /**
   * Lê as últimas N entradas do arquivo de log.
   * @param {number} limit
   */
  readRecent(limit = 150) {
    try {
      if (!fs.existsSync(this.logFile)) {
        return [];
      }
      const raw = fs.readFileSync(this.logFile, 'utf8');
      const lines = raw.trim().split(/\r?\n/).filter(Boolean);
      const slice = lines.slice(-limit).reverse();
      return slice.map((line) => {
        try {
          return JSON.parse(line);
        } catch {
          return {
            timestamp: '',
            level: 'INFO',
            event: 'RAW',
            message: line
          };
        }
      });
    } catch {
      return [];
    }
  }

  clear() {
    try {
      if (fs.existsSync(this.logFile)) {
        fs.writeFileSync(this.logFile, '', 'utf8');
      }
      this.info('LOG_CLEARED', 'Arquivo de log limpo pelo usuário.');
    } catch {
      // ignore
    }
  }
}

module.exports = { Logger };
