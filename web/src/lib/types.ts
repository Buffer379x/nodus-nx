export interface Ref { id: number; name: string; kind: string; status: string; status_name: string; archived: boolean; ip: string | null; sources: string[] }
export interface Row {
  id: number; name: string; kind: string; ip: string | null; more: number; network: number | null; vlan: number | null; status: string; status_name: string; sources: string[];
  host: number | null; host_name: string | null; up: string | null; category: number | null; location: string | null; seen: number | null; mac: string | null; detail: string | null; url: string | null;
  tags: number[]; flags: string[]; custom?: Record<string, string>; archived: boolean;
}
export interface Address { id: number; ip: string; network: number | null; network_auto: boolean; scope: string; assignment: string; state: string; origin: string; deviates: boolean; source: string | null; first_seen: number | null; last_seen: number | null }
export interface Interface { id: number; name: string | null; mac: string | null; mac_class: string | null; medium: string; uplink: number | null; uplink_detail: string | null; origin: string; reported: boolean; addresses: Address[] }
export interface Entity {
  id: number; kind: string; name: string; category: number | null; host: number | null; hostname: string | null; vendor: string | null; model: string | null; os: string | null; location: string | null;
  description: string | null; url: string | null; image: string | null; netmode: string | null; ports: string | null;
  bay: string | null; disk_media: string | null; disk_size: string | null; disk_rpm: string | null; disk_cache: string | null; disk_interface: string | null;
  disk_serial: string | null; disk_firmware: string | null; disk_fw_update: string | null; disk_made: string | null; disk_bought: string | null;
  status: string; last_seen: number | null; created_at: number; archived_at: number | null;
  sources: string[]; tags: number[]; custom: Record<string, string>; interfaces: Interface[];
}
export interface FieldInfo { field: string; value: string | null; from: string | null; values: Record<string, string>; set_at: number | null; acked?: string | null }
export interface Change { id: number; at: number; entity_id: number | null; subject: string; kind: string; field: string | null; old: string | null; new: string | null; source: string; operation_id: number | null; undoable: boolean }
export interface GroupItem { entity: Entity; row: Row; extra: Record<string, string> }
export interface PageInfo { id: number; title: string; created_at: number; updated_at: number; entities: Ref[] }
export interface JobRun { at: number; ok: boolean; duration: number | null; message: string | null }
export interface Job {
  id: number; name: string; integration: string | null; present: boolean; failed: boolean; entities: Ref[]; runs: JobRun[]; manual: Record<string, any>;
  observed: { name: string; description: string | null; enabled: boolean; next: number | null; repeat: string | null; days: number[]; keep: string | null; target: string | null; duration: number | null; source_size: number | null; source_files: number | null; target_size: number | null; versions: number | null; error_at: number | null; error: string | null } | null;
}
export interface GroupData { host: Ref | null; items: GroupItem[] }
export interface SmartResult { entity_id: number; status: 'ok' | 'warn' | 'fail' | 'none'; note: string | null }
export interface SmartTest { id: number; test_date: string; kind: string; note: string | null; created_at: number; archived_at: number | null; results: SmartResult[] }
/** Wovon der eingeblendete Verlauf handelt. Ohne Angabe vom ganzen Bestand. */
export interface TrailOf { entity?: number; children?: boolean; text?: string; title?: string }
export interface Detail {
  entity: Entity; row: Row; fields: FieldInfo[]; host: Ref | null; children: Ref[]; attached: { entity: Ref; detail: string | null; medium: string }[]; uplinks: Record<string, Ref>;
  conflicts: { ip: string; network: number; error: boolean; reason: string; others: Ref[] }[]; changes: Change[]; documented: Interface[]; links: Link[]; jobs: Job[]; pages: { id: number; title: string; updated_at: number }[];
}
export interface Link { id: number; source: string; integration: string; record_type: string; name: string; present: boolean; level: string | null; reason: string | null; first_seen: number; last_seen: number; extra: Record<string, string> }
export interface Range { id: number; from: string; to: string; type: 'dhcp' | 'reserved'; label: string | null; color?: number | null }
export interface Network { id: number; domain: string; cidr: string; vlan: number | null; name: string; description: string | null; gateway: string | null; origin: string; ranges: Range[] }
export interface AltMac { mac: string | null; interface: string | null; state: string; source: string | null }
export interface Member { address_id?: number; entity: Ref; ip: string; cell: string; state: string; assignment: string; scope: string; mac: string | null; medium: string; interface: string | null; seen: number | null; up: string | null; interfaces: number; deviates?: boolean; hostname?: string | null; tags?: number[]; source?: string | null; area_color?: number | null; alt_macs?: AltMac[] }
export interface NetDetail { network: Network; cells: string[]; first: string; size: number | null; members: Member[]; conflicts: { ip: string; kind: string; error: boolean; entities: Ref[] }[]; overlaps: { id: number; name: string; cidr: string }[]; gateway_entity: Ref | null }
export interface AssignedOverview {
  networks: { id: number; name: string; vlan: number | null; cidr: string; gateway: string | null; assigned: number; free: number | null; review: number; areas: { id: number; type: 'dhcp' | 'reserved'; label: string | null; from: string; to: string; color?: number | null }[] }[];
  items: { address_id: number; ip: string; network_id: number; network_name: string; vlan: number | null; area_color?: number | null; entity: Ref; hostname: string | null; tags?: number[]; state: string; cell: string; source: string | null; deviates: boolean }[];
}
export interface Named { id: number; name: string; count: number; color?: number | null }
export interface CustomField extends Named { type: string; options: string[] }
export interface ViewConfig { q: string; sort?: string; desc?: boolean; group?: string; columns?: string[] }
export interface View { id: number; name: string; config: ViewConfig }
export interface Module { id: string; version: string; available: boolean; enabled: boolean }
export interface Meta {
  user: string; revision: number; kinds: { id: string; name: string }[]; sources: { id: string; name: string }[]; keys: { key: string; text: string; free: boolean }[];
  categories: Named[]; tags: Named[]; fields: CustomField[]; networks: Network[]; views: View[]; modules: Module[]; settings: Record<string, any>; database: number; version: string;
}
export interface Tree {
  entities: number; archived: number; review: number; jobs: number; jobs_failed: number; disks: number; smart_tests?: number; pages: { id: number; title: string }[]; views: Named[]; hosts: { entity: Ref; container: number; vm: number; disk: number; other: number }[];
  networks: { id: number; name: string; vlan: number | null; cidr: string; v6: boolean; count: number; conflict: boolean; review?: number }[];
}
export interface ConflictInfo { ip: string; network: number; network_name: string; kind: 'current' | 'documented' | 'potential' | 'duplicate'; error: boolean; reason: string; claims: Claim[] }
export interface Claim { entity: Ref; mac: string | null; state: string; source: string | null; first: number | null; seen: number | null; involved: boolean }
export interface Boot { setup: boolean; setup_blocked: string | null; user: string | null; token: string | null; version: string; https: boolean; appearance: Record<string, any> | null; min_password: number }
export interface Session { id: string; created_at: number; last_used: number; ip: string | null; agent: string | null; current: boolean }
export interface Backup { name: string; size: number; at: number; kind: string; sha256: string | null }
export interface Report { points: { id: string; title: string; state: 'ok' | 'info' | 'warn' | 'fail'; text: string }[]; diagnosis?: string; fingerprint?: string; version: string | null; ok: boolean }
export interface Integration {
  id: number; kind: string; name: string; base_url: string; has_secret: boolean; tls_pin: string | null; enabled: boolean; interval_min: number; on_start: boolean; options: Record<string, any>; report: Report | null; passed: boolean;
  state: string; diagnosis: string | null; message: string | null; last_run: number | null; last_ok: number | null; next_run: number | null; records: number; running: boolean; locked: boolean;
}
export interface Run { id: number; started: number; finished: number; origin: string; result: 'ok' | 'partial' | 'error'; counts: Record<string, number>; diagnosis: string | null; message: string | null }
export interface Broken { id: number; name: string; kind: string; state: string; message: string | null; last_ok: number | null }
export interface CaseSide { entity: Ref; row: Row; macs: string[]; ips: string[] }
export interface CaseInfo { own: CaseSide | null; other: CaseSide | null; case: { id: number; source: string; integration: string; record_type: string; record_name: string; macs: string[]; ips: string[]; reasons: string[]; against: string[]; created_at: number } }
