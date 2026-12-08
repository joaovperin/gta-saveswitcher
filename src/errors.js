'use strict';

/**
 * Erro estruturado com mensagens claras em português para o usuário final,
 * incluindo causa provável, sugestão prática de solução e detalhes técnicos.
 */
class AppError extends Error {
  /**
   * @param {object} options
   * @param {string} options.code Código identificador do erro
   * @param {string} options.title Título curto e claro
   * @param {string} options.message Explicação legível do que aconteceu
   * @param {string} [options.suggestion] Ação recomendada para resolver
   * @param {number} [options.statusCode] HTTP status code (padrão 400)
   * @param {object} [options.details] Dados técnicos extras para diagnóstico
   * @param {string} [options.rollbackStatus] Resultado de rollback, se aplicável
   * @param {Error} [options.cause] Erro original
   */
  constructor({
    code = 'ERR_UNKNOWN',
    title = 'Ocorreu um erro inesperado',
    message = 'Algo deu errado durante a operação.',
    suggestion = 'Verifique os logs na aba "Logs & Diagnóstico" e tente novamente.',
    statusCode = 400,
    details = {},
    rollbackStatus = null,
    cause = null
  }) {
    super(message);
    this.name = 'AppError';
    this.code = code;
    this.title = title;
    this.suggestion = suggestion;
    this.statusCode = statusCode;
    this.details = details;
    this.rollbackStatus = rollbackStatus;
    if (cause) {
      this.cause = cause;
    }
  }

  toJSON() {
    return {
      ok: false,
      error: {
        code: this.code,
        title: this.title,
        message: this.message,
        suggestion: this.suggestion,
        rollbackStatus: this.rollbackStatus,
        details: {
          ...this.details,
          ...(this.cause ? {
            originalCode: this.cause.code || null,
            originalMessage: this.cause.message || String(this.cause)
          } : {})
        }
      }
    };
  }
}

/**
 * Converte erros brutos do Node.js / Windows em AppError com explicações claras.
 * @param {Error} err
 * @param {string} context Descrição da operação (ex: "copiar o save", "criar link simbólico")
 * @param {object} [extraDetails]
 * @returns {AppError}
 */
function translateSystemError(err, context = 'executar a operação', extraDetails = {}) {
  if (err instanceof AppError) {
    return err;
  }

  const code = err && err.code ? err.code : '';
  const targetPath = (err && err.path) || extraDetails.path || '';
  const pathHint = targetPath ? ` ("${targetPath}")` : '';

  if (code === 'EBUSY' || code === 'ETXTBSY') {
    return new AppError({
      code: 'ERR_FILE_LOCKED',
      title: 'Arquivo em uso por outro programa',
      message: `Não foi possível ${context} porque um arquivo ou pasta${pathHint} está bloqueado no momento.`,
      suggestion: 'Feche completamente o GTA VI, o Rockstar Games Launcher (verifique na bandeja do sistema perto do relógio) e qualquer sincronização do OneDrive, depois tente novamente.',
      statusCode: 409,
      details: { ...extraDetails, path: targetPath },
      cause: err
    });
  }

  if (code === 'EPERM' || code === 'EACCES') {
    return new AppError({
      code: 'ERR_PERMISSION_DENIED',
      title: 'Sem permissão ou acesso bloqueado',
      message: `O Windows bloqueou o acesso ao tentar ${context}${pathHint}.`,
      suggestion: 'Verifique se o jogo/launcher está fechado, se o "Acesso a Pastas Controlado" do Windows Defender não está bloqueando o Node.js, ou se a pasta exige permissão de Administrador.',
      statusCode: 403,
      details: { ...extraDetails, path: targetPath },
      cause: err
    });
  }

  if (code === 'ENOENT') {
    return new AppError({
      code: 'ERR_PATH_NOT_FOUND',
      title: 'Pasta ou arquivo não encontrado',
      message: `Não foi possível encontrar o caminho necessário ao ${context}${pathHint}.`,
      suggestion: 'Verifique nas Configurações se a pasta do save do jogo e a pasta do launcher ainda existem e não foram movidas ou renomeadas.',
      statusCode: 404,
      details: { ...extraDetails, path: targetPath },
      cause: err
    });
  }

  if (code === 'ENOSPC') {
    return new AppError({
      code: 'ERR_DISK_FULL',
      title: 'Espaço insuficiente em disco',
      message: `Não há espaço livre suficiente no disco para ${context}${pathHint}.`,
      suggestion: 'Libere espaço no disco (ou limpe backups antigos na aba "Backups") e tente novamente.',
      statusCode: 507,
      details: { ...extraDetails, path: targetPath },
      cause: err
    });
  }

  if (code === 'ENOTEMPTY') {
    return new AppError({
      code: 'ERR_DIR_NOT_EMPTY',
      title: 'Pasta não está vazia',
      message: `A pasta${pathHint} não pôde ser removida ou substituída porque ainda contém arquivos.`,
      suggestion: 'Verifique se algum programa está criando arquivos dentro da pasta enquanto o SaveSwitcher tenta alterá-la.',
      statusCode: 409,
      details: { ...extraDetails, path: targetPath },
      cause: err
    });
  }

  if (code === 'ENOTSUP' || code === 'EXDEV' || code === 'EINVAL') {
    return new AppError({
      code: 'ERR_FS_UNSUPPORTED',
      title: 'Operação não suportada pelo sistema de arquivos',
      message: `O disco ou pasta${pathHint} não suportou a operação ao ${context}.`,
      suggestion: 'Se você está usando o modo Link Simbólico (Junction) em um disco FAT32/exFAT ou pasta de rede, mude nas Configurações para o modo "Cópia Segura com Validação".',
      statusCode: 422,
      details: { ...extraDetails, path: targetPath },
      cause: err
    });
  }

  return new AppError({
    code: 'ERR_SYSTEM_FAILURE',
    title: 'Falha inesperada do sistema',
    message: `Ocorreu um erro ao ${context}: ${err && err.message ? err.message : String(err)}`,
    suggestion: 'Consulte os detalhes técnicos abaixo ou a aba "Logs & Diagnóstico". Nenhum backup anterior foi apagado.',
    statusCode: 500,
    details: { ...extraDetails, path: targetPath },
    cause: err
  });
}

module.exports = {
  AppError,
  translateSystemError
};
