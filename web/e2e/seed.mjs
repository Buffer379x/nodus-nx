// Füllt eine leere Instanz mit erfundenen Daten. Aufruf: node seed.mjs http://127.0.0.1:8420
// Adressen nur aus 10.77.0.0/16, MAC-Adressen nur aus 00:00:5e:00:53:xx.
export const USER = 'test', PASSWORD = 'nur-fuer-tests-1234';
export async function client(url) {
  let cookie = '', token = '';
  const call = async (method, path, body) => {
    const r = await fetch(url + '/api/v1' + path, { method, headers: { ...(cookie && { cookie }), ...(token && { 'x-nodus-token': token }), ...(body !== undefined && { 'content-type': 'application/json' }) }, body: body === undefined ? undefined : JSON.stringify(body) });
    const c = r.headers.get('set-cookie');
    if (c) cookie = c.split(';')[0];
    const t = await r.text();
    if (!r.ok) throw new Error(`${method} ${path} ${r.status} ${t}`);
    const j = t ? JSON.parse(t) : null;
    if (j?.token) token = j.token;
    return j;
  };
  const boot = await call('GET', '/boot');
  await call('POST', boot.setup ? '/setup' : '/login', { user: USER, password: PASSWORD });
  return call;
}
let n = 0;
const mac = () => `00:00:5e:00:53:${(++n % 256).toString(16).padStart(2, '0')}`;
export async function seed(call, extra = 0) {
  const net = (name, cidr, vlan, gateway, description) => call('POST', '/networks', { name, cidr, vlan, gateway, description, domain: '' });
  const mgmt = await net('Management', '10.77.10.0/24', 10, '10.77.10.1', 'Geräte der Infrastruktur');
  const srv = await net('Server', '10.77.20.0/24', 20, '10.77.20.1', 'Hosts und Dienste');
  const iot = await net('IoT', '10.77.33.0/24', 33, '10.77.33.1', 'Smarthome');
  await net('Gäste', '10.77.40.0/22', 40, '10.77.40.1', '');
  await net('Heim v6', 'fd77:10::/64', null, null, '');
  await call('POST', `/networks/${iot.id}/ranges`, { from: '10.77.33.100', to: '10.77.33.199', type: 'dhcp', label: '' });
  await call('POST', `/networks/${srv.id}/ranges`, { from: '10.77.20.240', to: '10.77.20.250', type: 'reserved', label: 'Labor' });
  const ent = (name, kind, ip, set = {}, tags = [], more = {}) => call('POST', '/entities', { set: { name, kind, ...set }, tags, interfaces: ip ? [{ name: null, mac: kind === 'container' ? null : mac(), medium: more.medium ?? 'lan', uplink: more.uplink ?? null, uplink_detail: more.detail ?? null, addresses: [].concat(ip).map((i) => ({ ip: i, assignment: more.assign ?? 'static', scope: 'lan' })) }] : [] });
  const gw = await ent('Torwart', 'gateway', ['10.77.10.1', '10.77.20.1'], { category: 'Netzwerk', location: 'Keller', vendor: 'Beispielwerk', model: 'GW-1' }, ['kritisch']);
  const sw = await ent('Verteiler', 'switch', '10.77.10.2', { category: 'Netzwerk', location: 'Keller', vendor: 'Beispielwerk', model: 'SW-24' }, ['kritisch'], { uplink: gw.id, detail: 'Port 1' });
  const ap = await ent('Funk Diele', 'ap', '10.77.10.5', { category: 'Netzwerk', location: 'Diele' }, [], { uplink: sw.id, detail: 'Port 7' });
  const atlas = await ent('atlas', 'server', ['10.77.20.10', 'fd77:10::10'], { category: 'Server', os: 'Unraid', location: 'Keller', url: 'http://10.77.20.10' }, ['kritisch', 'sicherung'], { uplink: sw.id, detail: 'Port 3' });
  const boreas = await ent('boreas', 'server', '10.77.20.11', { category: 'Server', os: 'Unraid', location: 'Dachboden' }, [], { uplink: sw.id, detail: 'Port 4' });
  for (const [i, c] of ['medienserver', 'fotosammlung', 'dokumente', 'passwoerter', 'proxy', 'metriken', 'rezepte', 'hausautomation'].entries()) await ent(c, 'container', '10.77.20.' + (30 + i), { host: String(i < 5 ? atlas.id : boreas.id), image: `beispiel/${c}:latest`, category: 'Dienste', netmode: 'br0', ports: '8080/tcp' });
  await ent('fenster-vm', 'vm', '10.77.20.60', { host: String(atlas.id), os: 'Windows' });
  for (const [i, x] of ['Steckdose Küche', 'Steckdose Bad', 'Thermostat Flur', 'Lampe Diele', 'Saugroboter', 'Wetterstation'].entries()) await ent(x, 'iot', '10.77.33.' + (100 + i * 3), { category: 'Smarthome', location: ['Küche', 'Bad', 'Flur', 'Diele', 'Flur', 'Garten'][i] }, [], { medium: 'wifi', uplink: ap.id, detail: 'WLAN IoT', assign: 'dhcp' });
  await ent('Fernseher', 'media', '10.77.33.20', { category: 'Unterhaltung', location: 'Wohnzimmer' });
  await ent('Drucker', 'printer', '10.77.33.20', { category: 'Büro', location: 'Büro' });
  await ent('Notebook Werkstatt', 'computer', '10.77.40.17');
  await ent('Archivplatte', 'disk', null, { host: String(atlas.id), vendor: 'Beispielwerk', model: 'HD-4' });
  await ent('Unklar', 'unknown', '192.0.2.5');
  await call('POST', '/views', { name: 'Kritisch', config: { q: 'tag:kritisch' } });
  for (let i = 0; i < extra; i++) await ent(`muster-${String(i).padStart(4, '0')}`, 'iot', `10.77.${100 + (i >> 8)}.${i & 255}`, { category: 'Last' });
  return { mgmt, srv, iot, atlas };
}
if (process.argv[1] === new URL(import.meta.url).pathname) { const c = await client(process.argv[2]); await seed(c, +(process.argv[3] ?? 0)); console.log('fertig'); }
