import { invoke } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { open } from '@tauri-apps/plugin-dialog';
import type {
  ApplyPresetResult,
  AppSettings,
  BootstrapState,
  BuildArtifact,
  BuildSanitizationResult,
  DiagnosticsReport,
  GameFileIntegrity,
  HardwareRig,
  KeybindRow,
  LaunchResult,
  MigrationReport,
  ModScanReport,
  MpClientStatus,
  MpPingResult,
  MpServerListSnapshot,
  MpSettings,
  MultiplayerState,
  NvProfileApplyResult,
  NvProfileStatus,
  PortLaunchOptions,
  PortableToolchainStatus,
  PrecompileProgress,
  PrecompileResult,
  RunnerOutput,
  SaveBackupEntry,
  ScanReport,
  SdkInstallResult,
  SmartPresetPlan,
  SmartPresetProfile,
  SyncSummary,
  ToolchainInstallResult,
  ToolchainReport,
  UpdateCheckResult,
  VendorDllVerification,
} from '../types/station';

export function isTauriDesktop(): boolean {
  return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
}

const WEB_FALLBACK_STATE: BootstrapState = {
  appName: 'HiVE Station',
  coreVersion: '0.5.1',
  runtimeRoot: '%LOCALAPPDATA%\\HiVE Station',
  savesVaultDir: '%LOCALAPPDATA%\\HiVE Station\\saves\\vault',
  quarantineDir: '%LOCALAPPDATA%\\HiVE Station\\quarantine',
  logsDir: '%LOCALAPPDATA%\\HiVE Station\\logs',
  settings: {
    schemaVersion: 1,
    autoUpdate: false,
    language: 'pt-BR',
    gameFolder: null,
    trustedGameSha256: null,
    sharedSaveMode: 'auto-sync',
    themeStyle: 'cyber-hive',
    themeAccent: 'gold',
    consoleMode: 'series-x',
    portSourceOverrides: {},
    portInstalledRevisions: {},
    portSaveModes: {},
    firstRunCompleted: true,
    launchOptions: {},
  },
  portwatchUpdatedAt: '2026-12-17',
  portwatchSource: 'Snapshot Offline',
  ports: [
    {
      entry: {
        rank: 1,
        name: 'HiVE EDITION — Bogdy V2.5.0',
        slug: 'hivequeen-victory',
        tier: 'hive',
        gitUrl: 'https://codeberg.org/HiveQueen27/HiVE_EDITION.git',
        supportsNvidia: true,
        supportsAmd: true,
        officialLocked: true,
        quarantined: false,
        quarantineReasonPt: null,
        quarantineReasonEn: null,
        summaryPt: 'Edição blindada oficial (Codeberg · 0 brechas · W^X · System32 Lock)',
        summaryEn: 'Official hardened edition (Codeberg · 0 breaches · W^X · System32 Lock)',
        metrics: {
          progressRtOff: 90.8,
          progressRtOn: 87.5,
          fpsRtOff: 29.4,
          fpsRtOn: 24.5,
          fpsNvidia: 29.8,
          fpsAmd: 28.9,
          testers: null,
          worksPercent: 94,
          crashesPerHour: 0.25,
          vramGb: 10.0,
          ramGb: 12.0,
          renderScalePercent: 80,
        },
      },
      installDir: '%LOCALAPPDATA%\\HiVE Station\\ports\\hivequeen-victory',
      sourceDir: '%LOCALAPPDATA%\\HiVE Station\\sources\\hivequeen-victory',
      sourcePresent: false,
      executable: null,
      hasExistingSettingsIni: false,
      sdks: {
        hasAgilityD3d12: false,
        hasDlss: false,
        hasDlssG: false,
        hasDlssD: false,
        hasStreamline: false,
        streamlineDllCount: 0,
        hasAmdFsr: false,
        amdFsrHashesVerified: false,
      },
      manifestStatus: { status: 'missing_on_disk' },
    },
    {
      entry: {
        rank: 2,
        name: 'HiVE EDITION — Vodka V0.8.1',
        slug: 'hivequeen-vodka',
        tier: 'hive',
        gitUrl: 'https://codeberg.org/HiveQueen27/Vodka_HiVE_EDITION.git',
        supportsNvidia: true,
        supportsAmd: true,
        officialLocked: true,
        quarantined: false,
        quarantineReasonPt: null,
        quarantineReasonEn: null,
        summaryPt: 'Edição blindada oficial #2 (Codeberg · 0 brechas · RTX 50 Blackwell · Multi-GPU)',
        summaryEn: 'Official hardened edition #2 (Codeberg · 0 breaches · RTX 50 Blackwell · Multi-GPU)',
        metrics: {
          progressRtOff: 92.8,
          progressRtOn: 92.5,
          fpsRtOff: 30.2,
          fpsRtOn: 28.9,
          fpsNvidia: 30.4,
          fpsAmd: 28.6,
          testers: null,
          worksPercent: 97,
          crashesPerHour: 0.21,
          vramGb: 10.0,
          ramGb: 12.0,
          renderScalePercent: 86,
        },
      },
      installDir: '%LOCALAPPDATA%\\HiVE Station\\ports\\hivequeen-vodka',
      sourceDir: '%LOCALAPPDATA%\\HiVE Station\\sources\\hivequeen-vodka',
      sourcePresent: false,
      executable: null,
      hasExistingSettingsIni: false,
      sdks: {
        hasAgilityD3d12: false,
        hasDlss: false,
        hasDlssG: false,
        hasDlssD: false,
        hasStreamline: false,
        streamlineDllCount: 0,
        hasAmdFsr: false,
        amdFsrHashesVerified: false,
      },
      manifestStatus: { status: 'missing_on_disk' },
    },
    {
      entry: {
        rank: 3,
        name: 'HiVE EDITION — CNF',
        slug: 'hivequeen-larp',
        tier: 'hive',
        gitUrl: 'https://codeberg.org/HiveQueen27/HiVE_CNF_CLEAN.git',
        supportsNvidia: true,
        supportsAmd: true,
        officialLocked: true,
        quarantined: false,
        quarantineReasonPt: null,
        quarantineReasonEn: null,
        summaryPt: 'Edição blindada oficial CNF/Larp (Codeberg · 0 brechas · isolada)',
        summaryEn: 'Official hardened CNF/Larp edition (Codeberg · 0 breaches · isolated)',
        metrics: {
          progressRtOff: 90.3,
          progressRtOn: 87.0,
          fpsRtOff: 28.9,
          fpsRtOn: 23.9,
          fpsNvidia: 28.5,
          fpsAmd: 30.3,
          testers: null,
          worksPercent: 92,
          crashesPerHour: 0.45,
          vramGb: 10.0,
          ramGb: 12.0,
          renderScalePercent: 75,
        },
      },
      installDir: '%LOCALAPPDATA%\\HiVE Station\\ports\\hivequeen-larp',
      sourceDir: '%LOCALAPPDATA%\\HiVE Station\\sources\\hivequeen-larp',
      sourcePresent: false,
      executable: null,
      hasExistingSettingsIni: false,
      sdks: {
        hasAgilityD3d12: false,
        hasDlss: false,
        hasDlssG: false,
        hasDlssD: false,
        hasStreamline: false,
        streamlineDllCount: 0,
        hasAmdFsr: false,
        amdFsrHashesVerified: false,
      },
      manifestStatus: { status: 'missing_on_disk' },
    },
    {
      entry: {
        rank: 99,
        name: 'VODKA',
        slug: 'vodka',
        tier: 'quarantined',
        gitUrl: 'https://github.com/skuza-oss/vodka',
        supportsNvidia: true,
        supportsAmd: false,
        officialLocked: true,
        quarantined: true,
        quarantineReasonPt: 'BLOQUEADO SOB REVISÃO DE SEGURANÇA — Sincronização, compilação e execução bloqueadas.',
        quarantineReasonEn: 'BLOCKED UNDER SECURITY REVIEW — Sync, build, and launch disabled.',
        summaryPt: 'QUARENTENA — Sincronização, compilação e execução bloqueadas.',
        summaryEn: 'QUARANTINED — Sync, build, and launch disabled.',
        metrics: {
          progressRtOff: 86.1,
          progressRtOn: null,
          fpsRtOff: null,
          fpsRtOn: null,
          fpsNvidia: null,
          fpsAmd: null,
          testers: null,
          worksPercent: null,
          crashesPerHour: null,
          vramGb: null,
          ramGb: null,
          renderScalePercent: null,
        },
      },
      installDir: '%LOCALAPPDATA%\\HiVE Station\\ports\\vodka',
      sourceDir: '%LOCALAPPDATA%\\HiVE Station\\sources\\vodka',
      sourcePresent: false,
      executable: null,
      hasExistingSettingsIni: false,
      sdks: {
        hasAgilityD3d12: false,
        hasDlss: false,
        hasDlssG: false,
        hasDlssD: false,
        hasStreamline: false,
        streamlineDllCount: 0,
        hasAmdFsr: false,
        amdFsrHashesVerified: false,
      },
      manifestStatus: { status: 'missing_on_disk' },
    },
  ],
  settingCatalog: [],
  sdkCatalog: [],
  legacyLocations: [],
  vaultStats: { files: 0, bytes: 0, latestModifiedUnix: null },
  lastMigration: null,
};

function requireDesktop(): void {
  if (!isTauriDesktop()) {
    throw new Error('This action requires the HiVE Station Windows desktop app.');
  }
}

export const windowControls = {
  async minimize() {
    if (isTauriDesktop()) await getCurrentWindow().minimize();
  },
  async toggleMaximize() {
    if (isTauriDesktop()) await getCurrentWindow().toggleMaximize();
  },
  async close() {
    if (isTauriDesktop()) await getCurrentWindow().close();
  },
};

export const stationApi = {
  async getBootstrapState(): Promise<BootstrapState> {
    if (!isTauriDesktop()) return WEB_FALLBACK_STATE;
    return invoke<BootstrapState>('get_bootstrap_state');
  },

  async refreshPortwatch(): Promise<BootstrapState> {
    requireDesktop();
    return invoke<BootstrapState>('refresh_portwatch');
  },

  async runInstallAndMigration(): Promise<MigrationReport> {
    requireDesktop();
    return invoke<MigrationReport>('run_install_and_migration');
  },

  async getMultiplayerState(): Promise<MultiplayerState> {
    if (!isTauriDesktop()) {
      return {
        settings: {
          nickname: 'Player',
          preferredHostSlug: 'hivequeen-victory',
          masterlistUrl: 'https://americasm.tech',
          favorites: [],
          allowDiscordIdentity: false,
          allowSteamIdentity: false,
        },
        clientStatus: {
          installed: false,
          dllPath: '%LOCALAPPDATA%\\HiVE Station\\mp\\americasm\\americasm.dll',
          sha256: null,
          pinnedSha256: null,
          verified: false,
          localSourceDir: null,
          bogdyReady: false,
          bogdyMpCompatible: false,
          vodkaReady: false,
          vodkaMpCompatible: false,
          cnfReady: false,
          cnfMpCompatible: false,
        },
        cachedServers: null,
      };
    }
    return invoke<MultiplayerState>('get_multiplayer_state');
  },

  async saveMultiplayerSettings(settings: MpSettings): Promise<MpSettings> {
    if (!isTauriDesktop()) return settings;
    return invoke<MpSettings>('save_multiplayer_settings', { settings });
  },

  async refreshMultiplayerServers(masterlistUrl?: string): Promise<MpServerListSnapshot> {
    requireDesktop();
    return invoke<MpServerListSnapshot>('refresh_multiplayer_servers', {
      masterlistUrl: masterlistUrl ?? null,
    });
  },

  async pingMultiplayerServer(endpoint: string): Promise<MpPingResult> {
    requireDesktop();
    return invoke<MpPingResult>('ping_multiplayer_server', { endpoint });
  },

  async prepareMultiplayerClient(sourceDir?: string | null): Promise<MpClientStatus> {
    requireDesktop();
    return invoke<MpClientStatus>('prepare_multiplayer_client', {
      sourceDir: sourceDir ?? null,
    });
  },

  async launchMultiplayerServer(
    hostSlug: string,
    connectTarget: string,
  ): Promise<LaunchResult> {
    requireDesktop();
    return invoke<LaunchResult>('launch_multiplayer_server', {
      hostSlug,
      connectTarget,
    });
  },

  async saveSettings(settings: AppSettings): Promise<AppSettings> {
    if (!isTauriDesktop()) return { ...settings, autoUpdate: false };
    return invoke<AppSettings>('save_settings', { settings });
  },

  async pickFolder(title: string): Promise<string | null> {
    requireDesktop();
    const selected = await open({ directory: true, multiple: false, title });
    return typeof selected === 'string' ? selected : null;
  },

  async auditPortSource(slug: string): Promise<ScanReport> {
    requireDesktop();
    return invoke<ScanReport>('audit_port_source', { slug });
  },

  async syncPortSource(slug: string): Promise<RunnerOutput<string>> {
    requireDesktop();
    return invoke<RunnerOutput<string>>('sync_port_source', { slug });
  },

  async installOfficialPrebuilt(slug: string): Promise<RunnerOutput<BuildArtifact>> {
    requireDesktop();
    return invoke<RunnerOutput<BuildArtifact>>('install_official_prebuilt', { slug });
  },

  async buildPort(
    slug: string,
    allowBreachOverride: boolean,
  ): Promise<RunnerOutput<BuildArtifact>> {
    requireDesktop();
    return invoke<RunnerOutput<BuildArtifact>>('build_port', {
      slug,
      allowBreachOverride,
    });
  },

  async launchPort(slug: string): Promise<LaunchResult> {
    requireDesktop();
    return invoke<LaunchResult>('launch_port', { slug });
  },

  async precompilePortPipelines(slug: string): Promise<PrecompileResult> {
    requireDesktop();
    return invoke<PrecompileResult>('precompile_port_pipelines', { slug });
  },

  async stopRunningPort(pid: number): Promise<void> {
    requireDesktop();
    return invoke<void>('stop_running_port', { pid });
  },

  async checkProcessRunning(pid: number): Promise<boolean> {
    if (!isTauriDesktop()) return false;
    return invoke<boolean>('check_process_running', { pid });
  },

  async readPortLog(slug: string, maxLines = 200): Promise<string[]> {
    if (!isTauriDesktop()) return [];
    return invoke<string[]>('read_port_log', { slug, maxLines });
  },

  async readPortOpsLog(slug: string, maxLines = 250): Promise<string[]> {
    if (!isTauriDesktop()) return [];
    return invoke<string[]>('read_port_ops_log', { slug, maxLines });
  },

  async sanitizePort(slug: string): Promise<BuildSanitizationResult> {
    requireDesktop();
    return invoke<BuildSanitizationResult>('sanitize_port', { slug });
  },

  async readPortSettings(slug: string): Promise<Record<string, string>> {
    if (!isTauriDesktop()) return {};
    return invoke<Record<string, string>>('read_port_settings', { slug });
  },

  async savePortSettings(
    slug: string,
    updates: Array<{ section: string; key: string; value: string }>,
  ): Promise<string | null> {
    requireDesktop();
    return invoke<string | null>('save_port_settings', {
      request: { slug, updates },
    });
  },

  async previewSmartPreset(
    slug: string,
    profile: SmartPresetProfile,
  ): Promise<SmartPresetPlan> {
    requireDesktop();
    return invoke<SmartPresetPlan>('preview_smart_preset', { slug, profile });
  },

  async applySmartPreset(
    slug: string,
    profile: SmartPresetProfile,
  ): Promise<ApplyPresetResult> {
    requireDesktop();
    return invoke<ApplyPresetResult>('apply_smart_preset', { slug, profile });
  },

  async runDiagnostics(portSlug: string | null): Promise<DiagnosticsReport> {
    requireDesktop();
    return invoke<DiagnosticsReport>('run_diagnostics', { portSlug });
  },

  async checkToolchain(): Promise<ToolchainReport> {
    if (!isTauriDesktop()) {
      return { readyToBuild: false, tools: [] };
    }
    return invoke<ToolchainReport>('check_toolchain');
  },

  async syncOfficialSdk(
    slug: string,
    sdkId: string,
    sourceRoot: string | null = null,
  ): Promise<VendorDllVerification[]> {
    requireDesktop();
    return invoke<VendorDllVerification[]>('sync_official_sdk', {
      slug,
      sdkId,
      sourceRoot,
    });
  },

  async installOfficialSdk(slug: string, sdkId: string): Promise<SdkInstallResult> {
    requireDesktop();
    return invoke<SdkInstallResult>('install_official_sdk', { slug, sdkId });
  },

  async queryNvProfile(): Promise<NvProfileStatus> {
    if (!isTauriDesktop()) {
      return {
        nvidiaAvailable: false,
        settingId: 0x001abc0f,
        targets: [],
        message: 'Disponível apenas no aplicativo desktop Windows.',
      };
    }
    return invoke<NvProfileStatus>('query_nv_profile');
  },

  async applyNvProfile(megabytes = 1024): Promise<NvProfileApplyResult> {
    requireDesktop();
    return invoke<NvProfileApplyResult>('apply_nv_profile', { megabytes });
  },

  async removeNvProfile(): Promise<NvProfileApplyResult> {
    requireDesktop();
    return invoke<NvProfileApplyResult>('remove_nv_profile');
  },

  async inspectPortableToolchain(): Promise<PortableToolchainStatus> {
    if (!isTauriDesktop()) {
      return {
        hasGit: false,
        gitPath: null,
        gitIsPortable: false,
        hasRust: false,
        cargoPath: null,
        rustIsPortable: false,
        hasMsvc: false,
        msvcPath: null,
        hasWindowsSdk: false,
        allReady: false,
      };
    }
    return invoke<PortableToolchainStatus>('inspect_portable_toolchain');
  },

  async installPortableMingit(): Promise<ToolchainInstallResult> {
    requireDesktop();
    return invoke<ToolchainInstallResult>('install_portable_mingit');
  },

  async installPortableRust(): Promise<ToolchainInstallResult> {
    requireDesktop();
    return invoke<ToolchainInstallResult>('install_portable_rust');
  },

  async checkLauncherUpdates(): Promise<UpdateCheckResult> {
    requireDesktop();
    return invoke<UpdateCheckResult>('check_launcher_updates');
  },

  async downloadAndLaunchUpdate(): Promise<string> {
    requireDesktop();
    return invoke<string>('download_and_launch_update');
  },

  async getPortLaunchOptions(slug: string): Promise<PortLaunchOptions> {
    if (!isTauriDesktop()) {
      return {
        extraArgs: '',
        envVars: {},
        hdr10: false,
        turboShaderPrecompile: false,
      };
    }
    return invoke<PortLaunchOptions>('get_port_launch_options', { slug });
  },

  async savePortLaunchOptions(
    slug: string,
    options: PortLaunchOptions,
  ): Promise<PortLaunchOptions> {
    requireDesktop();
    return invoke<PortLaunchOptions>('save_port_launch_options', { slug, options });
  },

  async loadPortKeybinds(slug: string): Promise<KeybindRow[]> {
    if (!isTauriDesktop()) return [];
    return invoke<KeybindRow[]>('load_port_keybinds', { slug });
  },

  async setFirstRunCompleted(completed: boolean): Promise<AppSettings> {
    requireDesktop();
    return invoke<AppSettings>('set_first_run_completed', { completed });
  },

  async scanMods(): Promise<ModScanReport> {
    if (!isTauriDesktop()) return { binaries: [], readErrors: [], truncated: false };
    return invoke<ModScanReport>('scan_mods');
  },

  async syncSaves(slug: string): Promise<SyncSummary> {
    requireDesktop();
    return invoke<SyncSummary>('sync_saves', { slug });
  },

  async listSaveBackups(): Promise<SaveBackupEntry[]> {
    if (!isTauriDesktop()) return [];
    return invoke<SaveBackupEntry[]>('list_save_backups');
  },

  async restoreSaveBackup(backupName: string): Promise<number> {
    requireDesktop();
    return invoke<number>('restore_save_backup', { backupName });
  },

  async importLegacySaves(legacyDir: string): Promise<SyncSummary> {
    requireDesktop();
    return invoke<SyncSummary>('import_legacy_saves', { legacyDir });
  },

  async verifyGameIntegrity(
    gameFolder: string,
    trustedSha256: string | null,
  ): Promise<GameFileIntegrity> {
    requireDesktop();
    return invoke<GameFileIntegrity>('verify_game_integrity', {
      gameFolder,
      trustedSha256,
    });
  },

  async detectHardwareOptIn(): Promise<HardwareRig> {
    requireDesktop();
    return invoke<HardwareRig>('detect_hardware_opt_in');
  },

  async openManagedFolder(
    target: 'root' | 'saves' | 'logs' | 'quarantine' | 'port' | 'source',
    slug?: string,
  ): Promise<void> {
    requireDesktop();
    return invoke<void>('open_managed_folder', { target, slug: slug ?? null });
  },

  async openExternalRepoUrl(url: string): Promise<void> {
    const cleaned = url.trim().replace(/\.git$/, '');
    let allowed = false;
    try {
      const parsed = new URL(cleaned);
      const host = parsed.hostname.toLowerCase();
      allowed =
        parsed.protocol === 'https:' &&
        !parsed.username &&
        !parsed.password &&
        !parsed.port &&
        (host === 'codeberg.org' ||
          host === 'github.com' ||
          host === 'portwatch-vi.xyz' ||
          host === 'www.portwatch-vi.xyz');
    } catch {
      allowed = false;
    }
    if (!allowed) {
      throw new Error('URL externa não permitida pela política de segurança.');
    }
    if (!isTauriDesktop()) {
      window.open(cleaned, '_blank', 'noopener,noreferrer');
      return;
    }
    return invoke<void>('open_external_repo_url', { url: cleaned });
  },

  async listenPrecompileProgress(
    onProgress: (progress: PrecompileProgress) => void,
  ): Promise<UnlistenFn> {
    if (!isTauriDesktop()) {
      return () => {};
    }
    return listen<PrecompileProgress>('precompile-progress', (event) => {
      onProgress(event.payload);
    });
  },
};
