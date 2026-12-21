export type PortTier =
  | 'hive'
  | 'emerald'
  | 'platinum'
  | 'gold'
  | 'silver'
  | 'bronze'
  | 'unranked'
  | 'quarantined';

export type ThemeStyle = 'cyber-hive' | 'liquid-glass';
export type ThemeAccent = 'gold' | 'cyan' | 'amethyst' | 'emerald' | 'silver';
export type SmartPresetProfile = 'performance' | 'balanced' | 'quality';

export interface PortMetrics {
  progressRtOff: number | null;
  progressRtOn: number | null;
  fpsRtOff: number | null;
  fpsRtOn: number | null;
  fpsNvidia: number | null;
  fpsAmd: number | null;
  testers: number | null;
  worksPercent: number | null;
  crashesPerHour: number | null;
  vramGb: number | null;
  ramGb: number | null;
  renderScalePercent: number | null;
}

export interface PortEntry {
  rank: number;
  name: string;
  slug: string;
  tier: PortTier;
  gitUrl: string;
  supportsNvidia: boolean;
  supportsAmd: boolean;
  officialLocked: boolean;
  quarantined: boolean;
  quarantineReasonPt: string | null;
  quarantineReasonEn: string | null;
  summaryPt: string;
  summaryEn: string;
  metrics: PortMetrics;
}

export interface OfficialSdkStatus {
  hasAgilityD3d12: boolean;
  hasDlss: boolean;
  hasDlssG: boolean;
  hasDlssD: boolean;
  hasStreamline: boolean;
  streamlineDllCount: number;
  hasAmdFsr: boolean;
  amdFsrHashesVerified: boolean;
}

export interface OfficialSdkTransparencyInfo {
  id: string;
  titlePt: string;
  titleEn: string;
  vendor: string;
  officialUrl: string;
  subfolder: string;
  exactDlls: string[];
  integrityCheckPt: string;
  integrityCheckEn: string;
}

export interface VendorDllVerification {
  fileName: string;
  sha256: string;
  hashMatched: boolean;
  authenticode: AuthenticodeReport;
  trusted: boolean;
}

export type BinaryVerifyOutcome =
  | { status: 'missing_on_disk' }
  | { status: 'not_pinned'; actual_sha256: string }
  | {
      status: 'matched';
      sha256: string;
      git_commit: string | null;
      audited_clean: boolean;
      breach_count: number;
    }
  | {
      status: 'binary_hash_mismatch';
      expected: string;
      actual: string;
      updated_utc: string;
    }
  | {
      status: 'shaders_hash_mismatch';
      expected: string;
      actual: string;
      updated_utc: string;
    };

export interface PortRuntimeCard {
  entry: PortEntry;
  installDir: string;
  sourceDir: string;
  sourcePresent: boolean;
  executable: string | null;
  hasExistingSettingsIni: boolean;
  sdks: OfficialSdkStatus;
  manifestStatus: BinaryVerifyOutcome;
}

export interface SdkInstallResult {
  sdkId: string;
  destination: string;
  files: VendorDllVerification[];
  log: string[];
}

export interface NvExeProfileStatus {
  exeName: string;
  profileFound: boolean;
  profileName: string;
  shaderHeapMb: number | null;
  message: string;
}

export interface NvProfileStatus {
  nvidiaAvailable: boolean;
  settingId: number;
  targets: NvExeProfileStatus[];
  message: string;
}

export interface NvProfileApplyResult {
  ok: boolean;
  nvidiaAvailable: boolean;
  shaderHeapMb: number;
  appliedTargets: string[];
  needsAdmin: boolean;
  message: string;
}

export interface PortableToolchainStatus {
  hasGit: boolean;
  gitPath: string | null;
  gitIsPortable: boolean;
  hasRust: boolean;
  cargoPath: string | null;
  rustIsPortable: boolean;
  hasMsvc: boolean;
  msvcPath: string | null;
  hasWindowsSdk: boolean;
  allReady: boolean;
}

export interface ToolchainInstallResult {
  tool: string;
  installedPath: string;
  versionTag: string | null;
  sha256: string | null;
  log: string[];
}

export interface UpdateCheckResult {
  currentVersion: string;
  latestVersion: string;
  hasUpdate: boolean;
  releaseUrl: string;
  releaseNotes: string;
  installerUrl: string | null;
  installerName: string | null;
  expectedSha256: string | null;
}

export interface PortLaunchOptions {
  extraArgs: string;
  envVars: Record<string, string>;
  hdr10: boolean;
  turboShaderPrecompile: boolean;
}

export interface KeybindRow {
  action: string;
  keys: string[];
}

export interface AppSettings {
  schemaVersion: number;
  autoUpdate: boolean;
  language: 'pt-BR' | 'en';
  gameFolder: string | null;
  trustedGameSha256: string | null;
  sharedSaveMode: string;
  themeStyle: ThemeStyle;
  themeAccent: ThemeAccent;
  consoleMode: 'series-x' | 'series-s';
  portSourceOverrides: Record<string, string>;
  portInstalledRevisions: Record<string, string>;
  portSaveModes: Record<string, string>;
  firstRunCompleted: boolean;
  launchOptions: Record<string, PortLaunchOptions>;
}

export interface SettingValue {
  value: string;
  label: string;
}

export interface PortSetting {
  key: string;
  label: string;
  section: string;
  values: SettingValue[];
}

export interface LegacyLocation {
  kind:
    | 'hive_queen_wpf_app_data'
    | 'hive_queen_larp_install'
    | 'hive_queen_hub_prototype'
    | 'legacy_origin_root';
  path: string;
  hasSaves: boolean;
  hasConfig: boolean;
}

export interface SaveFolderStats {
  files: number;
  bytes: number;
  latestModifiedUnix: number | null;
}

export interface SaveBackupEntry {
  name: string;
  path: string;
  files: number;
  bytes: number;
}

export interface MigrationReport {
  ranAtUnix: number;
  selfInstalled: boolean;
  installedExePath: string | null;
  shortcutCreated: boolean;
  configMigrated: boolean;
  gameFolderMigrated: string | null;
  savesDiscovered: number;
  savesCopiedToVault: number;
  savesCopiedToPorts: number;
  savesSha256Verified: number;
  safetyBackupDir: string | null;
  sdksMigrated: number;
  settingsIniMigrated: number;
  legacyDirsCleaned: string[];
  legacyShortcutsRemoved: string[];
  cleanupSkippedForSafety: boolean;
  notes: string[];
  errors: string[];
}

export interface BootstrapState {
  appName: string;
  coreVersion: string;
  runtimeRoot: string;
  savesVaultDir: string;
  quarantineDir: string;
  logsDir: string;
  settings: AppSettings;
  portwatchUpdatedAt: string;
  portwatchSource: string;
  ports: PortRuntimeCard[];
  settingCatalog: PortSetting[];
  sdkCatalog: OfficialSdkTransparencyInfo[];
  legacyLocations: LegacyLocation[];
  vaultStats: SaveFolderStats;
  lastMigration: MigrationReport | null;
}

export type Severity = 'critical' | 'high' | 'medium';

export interface SourceFinding {
  severity: Severity;
  relativePath: string;
  line: number;
  rule: string;
  explanationPt: string;
  explanationEn: string;
  evidence: string;
}

export interface ScanReport {
  root: string;
  filesScanned: number;
  findings: SourceFinding[];
  readErrors: string[];
}

export interface AuthenticodeReport {
  valid: boolean;
  status: string | { invalid: string };
  signer: string;
}

export interface ModBinary {
  scope: string;
  path: string;
  sha256: string;
  risk: 'high_risk_proxy' | 'third_party_asi' | 'mod_folder_dll' | 'unexpected_dll';
  authenticode: AuthenticodeReport;
  reviewNotePt: string;
  reviewNoteEn: string;
}

export interface ModScanReport {
  binaries: ModBinary[];
  readErrors: string[];
  truncated: boolean;
}

export interface SyncSummary {
  copiedToVault: number;
  copiedToPort: number;
  backedUpFiles: number;
  conflicts: number;
}

export interface BuildSanitizationResult {
  deletedDirectories: number;
  manifestEntryRemoved: boolean;
  clearedPaths: string[];
  unlinkedJunctions: string[];
  errors: string[];
}

export type GameFileIntegrity =
  | { status: 'missing' }
  | { status: 'digest_computed_no_reference'; actual: string }
  | { status: 'match'; digest: string }
  | { status: 'mismatch'; expected: string; actual: string };

export interface HardwareRig {
  cpu: string;
  gpu: string;
  gpuVendor: string;
  vramGb: number;
  ramGb: number;
}

export interface SmartPresetPlan {
  rig: HardwareRig;
  portSlug: string;
  engineFamily: string;
  profile: SmartPresetProfile;
  gpuTierLabel: string;
  consoleMode: string;
  resolution: string;
  upscalerSummary: string;
  summaryPt: string;
  summaryEn: string;
  iniSettings: Record<string, string>;
}

export interface ApplyPresetResult {
  appliedDirectly: boolean;
  backupOrStagedPath: string | null;
  message: string;
}

export interface DiagnosticCheck {
  id: string;
  severity: 'critical' | 'warn' | 'ok' | 'info';
  category: string;
  titlePt: string;
  titleEn: string;
  summaryPt: string;
  summaryEn: string;
  detail: string;
}

export interface DiagnosticsReport {
  rig: HardwareRig;
  conflictingOverlays: string[];
  checks: DiagnosticCheck[];
  criticalCount: number;
  warnCount: number;
  okCount: number;
}

export interface ToolchainToolStatus {
  name: string;
  available: boolean;
  version: string;
  installHint: string;
}

export interface ToolchainReport {
  readyToBuild: boolean;
  tools: ToolchainToolStatus[];
}

export interface RunnerOutput<T> {
  value: T;
  log: string[];
}

export interface BuildArtifact {
  source: string;
  executable: string;
  revision: string | null;
  sha256: string;
  breachCount: number;
}

export interface PrecompileResult {
  ok: boolean;
  cacheDir: string;
  threads: number;
  log: string[];
  message: string;
}

export interface PrecompileProgress {
  slug: string;
  current: number | null;
  total: number | null;
  percent: number | null;
  line: string;
}

export interface LaunchResult {
  pid: number;
  executable: string;
  logFile: string;
  verification: BinaryVerifyOutcome;
  saveSync: SyncSummary | null;
}

export interface MpSettings {
  nickname: string;
  preferredHostSlug: string;
  masterlistUrl: string;
  favorites: string[];
  allowDiscordIdentity: boolean;
  allowSteamIdentity: boolean;
}

export interface MpServerEntry {
  serverId: string;
  name: string;
  endpoint: string;
  joinUrl: string | null;
  connectTarget: string;
  profile: string;
  players: number;
  maxPlayers: number;
  peak24h: number | null;
  tags: string[];
  whitelisted: boolean;
  privacy: boolean;
  description: string | null;
  website: string | null;
  discord: string | null;
  resourceCount: number | null;
  lastSeenUnix: number | null;
}

export interface MpServerListSnapshot {
  fetchedAtUnix: number;
  sourceUrl: string;
  servers: MpServerEntry[];
}

export interface MpClientStatus {
  installed: boolean;
  signaturesInstalled?: boolean;
  dllPath: string;
  sha256: string | null;
  pinnedSha256: string | null;
  verified: boolean;
  localSourceDir: string | null;
  bogdyReady: boolean;
  bogdyMpCompatible: boolean;
  vodkaReady: boolean;
  vodkaMpCompatible: boolean;
  cnfReady: boolean;
  cnfMpCompatible: boolean;
}

export interface MpPingResult {
  endpoint: string;
  reachable: boolean;
  rttMs: number | null;
  note: string;
}

export interface MultiplayerState {
  settings: MpSettings;
  clientStatus: MpClientStatus;
  cachedServers: MpServerListSnapshot | null;
}

export type NavSection = 'library' | 'multiplayer' | 'community' | 'mods' | 'settings';
