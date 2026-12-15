'use strict';

const fs = require('fs');
const path = require('path');
const os = require('os');
const { writeJsonAtomic, readJsonSafe } = require('./fs-utils');
const { AppError, translateSystemError } = require('./errors');

const DEFAULT_CONFIG = {
  version: 1,
  gameSaveDir: '',
  launcherDir: '',
  launcherExe: '',
  launcherArgs: '',
  disableTrueKeys: false,
  disableAchievements: false,
  switchMode: 'junction', // 'junction' | 'copy'
  autoBackupBeforePlay: true,
  maxAutoBackups: 25,
  activeProfileId: null,
  selectedProfileId: null,
  activeSession: null, // { profileId, profileName, appliedAt, mode, fingerprint }
  launchers: [],
  selectedLauncherId: null,
  disableAds: false
};

class AppStore {
  /**
   * @param {string} [customDataDir] Opcional (para testes); padrão: %APPDATA%\GTAVISaveSwitcher
   */
  constructor(customDataDir = null) {
    const appDataBase = process.env.APPDATA || path.join(os.homedir(), 'AppData', 'Roaming');
    this.dataDir = path.resolve(
      customDataDir || process.env.GTAVI_SWITCHER_DATA_DIR || path.join(appDataBase, 'GTAVISaveSwitcher')
    );
    this.configFile = path.join(this.dataDir, 'config.json');
    this.profilesDir = path.join(this.dataDir, 'profiles');
    this.backupsDir = path.join(this.dataDir, 'backups');
    this.logsDir = path.join(this.dataDir, 'logs');

    this.ensureStructure();
  }

  ensureStructure() {
    try {
      fs.mkdirSync(this.dataDir, { recursive: true });
      fs.mkdirSync(this.profilesDir, { recursive: true });
      fs.mkdirSync(this.backupsDir, { recursive: true });
      fs.mkdirSync(this.logsDir, { recursive: true });
      if (!fs.existsSync(this.configFile)) {
        writeJsonAtomic(this.configFile, { ...DEFAULT_CONFIG });
      }
    } catch (err) {
      throw translateSystemError(err, 'inicializar a pasta do aplicativo no AppData', {
        path: this.dataDir
      });
    }
  }

  getConfig() {
    this.ensureStructure();
    const loaded = readJsonSafe(this.configFile, null);
    if (!loaded || typeof loaded !== 'object') {
      return { ...DEFAULT_CONFIG };
    }
    return { ...DEFAULT_CONFIG, ...loaded };
  }

  saveConfig(nextConfig) {
    const merged = { ...DEFAULT_CONFIG, ...nextConfig };
    writeJsonAtomic(this.configFile, merged);
    return merged;
  }

  updateConfig(partial) {
    const current = this.getConfig();
    return this.saveConfig({ ...current, ...partial });
  }

  getProfileRoot(profileId) {
    return path.join(this.profilesDir, profileId);
  }

  getProfileMetaPath(profileId) {
    return path.join(this.getProfileRoot(profileId), 'meta.json');
  }

  getProfileSaveDir(profileId) {
    return path.join(this.getProfileRoot(profileId), 'save');
  }

  getProfileAchievementsDir(profileId) {
    return path.join(this.getProfileRoot(profileId), 'achievements');
  }

  listProfilesRaw() {
    this.ensureStructure();
    let entries = [];
    try {
      entries = fs.readdirSync(this.profilesDir, { withFileTypes: true });
    } catch (err) {
      throw translateSystemError(err, 'listar os perfis salvos no AppData', { path: this.profilesDir });
    }

    const profiles = [];
    for (const entry of entries) {
      if (!entry.isDirectory()) continue;
      const metaPath = this.getProfileMetaPath(entry.name);
      const meta = readJsonSafe(metaPath, null);
      if (meta && meta.id) {
        profiles.push(meta);
      }
    }
    profiles.sort((a, b) => (b.lastUsedAt || b.createdAt || '').localeCompare(a.lastUsedAt || a.createdAt || ''));
    return profiles;
  }

  getProfileRaw(profileId) {
    if (!profileId) return null;
    const meta = readJsonSafe(this.getProfileMetaPath(profileId), null);
    return meta && meta.id ? meta : null;
  }

  requireProfile(profileId) {
    const profile = this.getProfileRaw(profileId);
    if (!profile) {
      throw new AppError({
        code: 'ERR_PROFILE_NOT_FOUND',
        title: 'Perfil não encontrado',
        message: `O perfil "${profileId || '(vazio)'}" não existe mais ou foi removido.`,
        suggestion: 'Atualize a lista de perfis e selecione um perfil válido.',
        statusCode: 404,
        details: { profileId }
      });
    }
    return profile;
  }

  saveProfileMeta(profile) {
    writeJsonAtomic(this.getProfileMetaPath(profile.id), profile);
    return profile;
  }

  getBackupRoot(backupId) {
    return path.join(this.backupsDir, backupId);
  }

  getBackupMetaPath(backupId) {
    return path.join(this.getBackupRoot(backupId), 'backup-meta.json');
  }

  getBackupSaveDir(backupId) {
    return path.join(this.getBackupRoot(backupId), 'save');
  }

  listBackupsRaw() {
    this.ensureStructure();
    let entries = [];
    try {
      entries = fs.readdirSync(this.backupsDir, { withFileTypes: true });
    } catch (err) {
      throw translateSystemError(err, 'listar os backups', { path: this.backupsDir });
    }

    const backups = [];
    for (const entry of entries) {
      if (!entry.isDirectory()) continue;
      const meta = readJsonSafe(this.getBackupMetaPath(entry.name), null);
      if (meta && meta.id) {
        backups.push(meta);
      }
    }
    backups.sort((a, b) => (b.createdAt || '').localeCompare(a.createdAt || ''));
    return backups;
  }

  requireBackup(backupId) {
    const meta = readJsonSafe(this.getBackupMetaPath(backupId), null);
    if (!meta || !meta.id) {
      throw new AppError({
        code: 'ERR_BACKUP_NOT_FOUND',
        title: 'Backup não encontrado',
        message: `O backup "${backupId || '(vazio)'}" não foi encontrado no disco.`,
        suggestion: 'Atualize a lista de backups.',
        statusCode: 404,
        details: { backupId }
      });
    }
    return meta;
  }
}

module.exports = { AppStore, DEFAULT_CONFIG };
