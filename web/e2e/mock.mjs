// Erfundene Gegenstellen für die Durchläufe. Alle Namen, Adressen und Schlüssel sind ausgedacht.
import { createServer } from 'node:http';

export const KEY = 'schluessel-4711';
const ct = (name, image, network, ip, mac, state = 'RUNNING') => ({ id: 's:' + name, names: ['/' + name], image, state, labels: {}, ports: [], hostConfig: { networkMode: network }, networkSettings: { Networks: network === 'host' ? {} : { [network]: { IPAMConfig: ip ? { IPv4Address: ip } : null, IPAddress: state === 'RUNNING' ? ip : '', MacAddress: mac ?? '' } } } });

export const state = {
  containers: [ct('drehbank', 'beispiel/drehbank:1', 'br0', '10.77.50.31', '02:42:0a:4d:32:1f'), ct('fraese', 'beispiel/fraese:2', 'br0', '10.77.50.32', '02:42:0a:4d:32:20', 'EXITED'), ct('messuhr', 'beispiel/messuhr', 'host', '')],
};

function graphql(q) {
  if (q.includes('versions')) return { info: { os: { hostname: 'werkbank' }, versions: { core: { unraid: '7.2.0', api: '4.32.1' } }, baseboard: { manufacturer: 'Beispielwerk', model: 'B-1' }, system: {} } };
  if (q.includes('networkInterfaces')) return { info: { networkInterfaces: [{ name: 'br0', macAddress: '00:00:5e:00:53:e0', internal: false, ipv4Addresses: [{ address: '10.77.50.30' }], ipv6Addresses: [] }] } };
  if (q.includes('ipam')) return { docker: { networks: [{ name: 'br0', driver: 'macvlan', ipam: { Config: [{ Subnet: '10.77.50.0/24', Gateway: '10.77.50.1' }] }, options: { parent: 'br0' } }] } };
  if (q.includes('containers')) return { docker: { containers: state.containers } };
  if (q.includes('domains')) return { vms: { domains: [{ id: 's:vm-1', name: 'zeichenbrett', state: 'RUNNING' }] } };
  if (q.includes('serialNum')) return { disks: [{ device: '/dev/sdb', type: 'HD', name: 'HD-4000', vendor: 'Beispielwerk', size: 4e12, firmwareRevision: '1A', serialNum: 'S77-0001', interfaceType: 'SATA', smartStatus: 'OK' }] };
  if (q.includes('parities')) return { array: { parities: [], disks: [{ idx: 1, name: 'disk1', device: 'sdb', size: 4e9, status: 'DISK_OK', type: 'DATA', comment: '', fsType: 'xfs', rotational: true }], caches: [] } };
  return { server: { name: 'Werkbank', lanip: '10.77.50.30' } };
}

const pg = (l) => ({ offset: 0, limit: 200, count: l.length, totalCount: l.length, data: l });
state.devices = [
  { id: 'd1', name: 'Haupttor', model: 'GW-1', macAddress: '00:00:5e:00:53:d1', ipAddress: '203.0.113.7', state: 'ONLINE', supported: true, features: ['gateway', 'switching'], interfaces: ['ports'], firmwareVersion: '4.1', firmwareUpdatable: false },
  { id: 'd2', name: 'Verteiler', model: 'SW-8', macAddress: '00:00:5e:00:53:d2', ipAddress: '10.77.50.2', state: 'ONLINE', supported: true, features: ['switching'], interfaces: ['ports'], firmwareUpdatable: false },
  { id: 'd3', name: 'Funkmast', model: 'AP-1', macAddress: '00:00:5e:00:53:d3', ipAddress: '10.77.50.3', state: 'ONLINE', supported: true, features: ['accessPoint'], interfaces: ['radios'], firmwareUpdatable: false },
];
state.clients = [
  { id: 'c1', type: 'WIRED', name: 'werkbank', macAddress: '00:00:5e:00:53:e0', ipAddress: '10.77.50.30', uplinkDeviceId: 'd2', access: { type: 'DEFAULT' } },
  { id: 'c2', type: 'WIRED', name: 'drehbank', macAddress: '02:42:0a:4d:32:1f', ipAddress: '10.77.50.31', uplinkDeviceId: 'd2', access: { type: 'DEFAULT' } },
  { id: 'c3', type: 'WIRELESS', name: 'Handscanner', macAddress: '02:00:5e:00:53:e3', ipAddress: '10.77.50.43', uplinkDeviceId: 'd3', access: { type: 'DEFAULT' } },
  { id: 'c4', type: 'VPN', name: 'unterwegs', ipAddress: '10.77.99.2', access: { type: 'DEFAULT' } },
];
const net = { id: 'n1', name: 'Halle', management: 'GATEWAY', enabled: true, vlanId: 51, default: false, metadata: {}, ipv4Configuration: { hostIpAddress: '10.77.51.1', prefixLength: 24, autoScaleEnabled: false, dhcpConfiguration: { mode: 'SERVER', ipAddressRange: { start: '10.77.51.100', stop: '10.77.51.199' }, leaseTimeSeconds: 86400 } } };
function unifi(path) {
  const up = { d2: 'd1', d3: 'd2' }, p = path.split('?')[0].replace('/proxy/network/integration', '');
  if (p === '/v1/info') return { applicationVersion: '11.1.61' };
  if (p === '/v1/sites') return pg([{ id: 's1', internalReference: 'default', name: 'Werkstatt' }]);
  if (p === '/v1/sites/s1/devices') return pg(state.devices);
  if (p.startsWith('/v1/sites/s1/devices/')) { const d = state.devices.find((x) => p.endsWith('/' + x.id)); return { ...d, uplink: up[d.id] ? { deviceId: up[d.id] } : undefined }; }
  if (p === '/v1/sites/s1/clients') return pg(state.clients);
  if (p === '/v1/sites/s1/networks') return pg([{ ...net, ipv4Configuration: undefined }]);
  if (p === '/v1/sites/s1/networks/n1') return net;
}

const network = (name, ip, mac, fixed) => ({ [name]: { IPAMConfig: fixed ? { IPv4Address: ip } : null, IPAddress: ip, MacAddress: mac } });
export const docker = {
  '/info': { Name: 'schuppen', OperatingSystem: 'Beispiel OS 1', ServerVersion: '29.0.1' },
  '/networks': [{ Name: 'bridge', Driver: 'bridge', IPAM: { Config: [{ Subnet: '172.17.0.0/16' }] }, Options: {} }, { Name: 'feld', Driver: 'macvlan', IPAM: { Config: [{ Subnet: '10.77.50.0/24', Gateway: '10.77.50.1' }] }, Options: { parent: 'eth0.50' } }],
  '/containers/json': [
    { Id: 'aa1', Names: ['/saege'], Image: 'beispiel/saege:3', State: 'running', Ports: [{ IP: '0.0.0.0', PrivatePort: 80, PublicPort: 8088, Type: 'tcp' }], Labels: { 'com.docker.compose.project': 'holz' }, HostConfig: { NetworkMode: 'bridge' }, NetworkSettings: { Networks: network('bridge', '172.17.0.3', '02:42:ac:11:00:03') } },
    { Id: 'aa2', Names: ['/hobel'], Image: 'beispiel/hobel', State: 'exited', Ports: [], Labels: {}, HostConfig: { NetworkMode: 'feld' }, NetworkSettings: { Networks: network('feld', '10.77.50.61', '02:42:0a:4d:32:3d', true) } },
  ],
};
const stamp = (d) => d.toISOString().replace(/[-:]|\.\d+/g, '');
const DAY = 864e5;
state.jobs = () => {
  const today = new Date(); today.setUTCHours(1, 30, 0, 0);
  const last = today > new Date() ? new Date(today - DAY) : today;
  const job = (id, name, extra, meta, schedule) => ({ Backup: { ID: id, Name: name, Description: extra.text ?? '', Enabled: true, IsTemporary: false, TargetURL: extra.url, Settings: [{ Name: 'passphrase', Value: 'nie-zeigen-77' }, { Name: extra.keep[0], Value: extra.keep[1] }], Metadata: meta }, Schedule: schedule });
  return [
    job('1', 'Fotos', { text: 'Bilder und Alben', url: 'webdavs://ziel.invalid/x?auth-password=nie-zeigen-78', keep: ['retention-policy', '1W:1D,4W:1W,12M:1M'] }, { LastBackupStarted: stamp(last), LastBackupFinished: stamp(new Date(+last + 1333e3)), LastBackupDuration: '00:22:13.5', SourceFilesSize: '412000000000', SourceFilesCount: '48211', TargetFilesSize: '390000000000', BackupListCount: '21' }, { Time: new Date(+last + DAY).toISOString(), Repeat: '1D', AllowedDays: [] }),
    job('2', 'Dokumente', { url: 'file:///mnt/ziel', keep: ['keep-versions', '10'] }, { LastBackupStarted: stamp(new Date(last - 2 * DAY)), LastBackupDuration: '00:01:02', SourceFilesSize: '9800000000', SourceFilesCount: '3120', LastErrorDate: stamp(new Date(+last + 9e5)), LastErrorMessage: 'Ziel nicht erreichbar' }, { Time: new Date(+last + DAY + 9e5).toISOString(), Repeat: '1D', AllowedDays: ['mon', 'tue', 'wed', 'thu', 'fri', 'sat', 'sun'] }),
  ];
};
function duplicati(q, body) {
  if (q.url === '/api/v1/auth/login' && q.method === 'POST') return JSON.parse(body || '{}').Password === KEY ? [200, { AccessToken: 'kurz-lebig' }] : [401, { Error: 'x' }];
  if (q.headers.authorization !== 'Bearer kurz-lebig' || q.method !== 'GET') return [401, {}];
  if (q.url === '/api/v1/backups') return [200, state.jobs()];
  if (q.url === '/api/v1/systeminfo') return [200, { ServerVersion: '2.3.0.4' }];
  return [404, {}];
}

/** Startet alle Gegenstellen und liefert die Grundadresse. */
export async function mock(host = '127.0.0.1') {
  const s = createServer((q, r) => {
    let b = '';
    q.on('data', (c) => (b += c));
    q.on('end', () => {
      const send = (code, o) => { r.writeHead(code, { 'content-type': 'application/json' }); r.end(JSON.stringify(o)); };
      if (state.down) return send(503, {});
      if (q.url === '/graphql') return q.headers['x-api-key'] === KEY ? send(200, { data: graphql(b) }) : send(401, {});
      if (q.url.startsWith('/proxy/network/integration/')) { const x = q.method === 'GET' ? unifi(q.url) : null; return q.headers['x-api-key'] !== KEY ? send(401, { code: 'unauthorized' }) : x ? send(200, x) : send(404, {}); }
      if (q.url.startsWith('/api/v1/')) return send(...duplicati(q, b));
      const d = q.method === 'GET' && docker[q.url.split('?')[0]];
      if (d) return send(200, d);
      send(404, {});
    });
  });
  await new Promise((f) => s.listen(0, host, f));
  return { url: `http://${host}:${s.address().port}`, close: () => s.close() };
}
