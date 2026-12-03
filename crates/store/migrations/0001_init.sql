-- Schema 1. Zeiten sind Millisekunden seit 1970 (UTC), Adressen 16 Byte (IPv4 eingebettet).
CREATE TABLE user (
  id INTEGER PRIMARY KEY,
  name TEXT NOT NULL UNIQUE COLLATE NOCASE,
  password TEXT NOT NULL,
  created_at INTEGER NOT NULL
) STRICT;

CREATE TABLE session (
  token_hash BLOB PRIMARY KEY,
  user_id INTEGER NOT NULL REFERENCES user(id) ON DELETE CASCADE,
  csrf TEXT NOT NULL,
  created_at INTEGER NOT NULL,
  last_used INTEGER NOT NULL,
  expires_at INTEGER NOT NULL,
  ip TEXT,
  agent TEXT
) STRICT, WITHOUT ROWID;

CREATE TABLE setting (key TEXT PRIMARY KEY, value TEXT NOT NULL) STRICT, WITHOUT ROWID;
CREATE TABLE module (id TEXT PRIMARY KEY, enabled INTEGER NOT NULL) STRICT, WITHOUT ROWID;

CREATE TABLE category (id INTEGER PRIMARY KEY, name TEXT NOT NULL UNIQUE COLLATE NOCASE) STRICT;
CREATE TABLE tag (id INTEGER PRIMARY KEY, name TEXT NOT NULL UNIQUE COLLATE NOCASE) STRICT;
CREATE TABLE custom_field (
  id INTEGER PRIMARY KEY,
  name TEXT NOT NULL UNIQUE COLLATE NOCASE,
  type TEXT NOT NULL CHECK (type IN ('text','number','date','url','bool','select')),
  options TEXT NOT NULL DEFAULT '[]'
) STRICT;

-- Die Wertspalten sind berechnet (siehe source_record und field_override).
CREATE TABLE entity (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  kind TEXT NOT NULL DEFAULT 'unknown',
  name TEXT NOT NULL DEFAULT '',
  category_id INTEGER REFERENCES category(id) ON DELETE SET NULL,
  host_id INTEGER REFERENCES entity(id) ON DELETE SET NULL,
  hostname TEXT, vendor TEXT, model TEXT, os TEXT, location TEXT, description TEXT,
  url TEXT, image TEXT, netmode TEXT, ports TEXT,
  status TEXT NOT NULL DEFAULT 'documented',
  first_seen INTEGER, last_seen INTEGER,
  created_at INTEGER NOT NULL,
  archived_at INTEGER
) STRICT;
CREATE INDEX entity_host ON entity(host_id);

CREATE TABLE source_record (
  id INTEGER PRIMARY KEY,
  source TEXT NOT NULL CHECK (source IN ('unifi','unraid','import')),
  integration_id INTEGER,
  import_batch_id INTEGER,
  record_type TEXT NOT NULL,
  external_key TEXT NOT NULL,
  attrs TEXT NOT NULL,
  attrs_hash BLOB NOT NULL,
  present INTEGER NOT NULL DEFAULT 1,
  first_seen INTEGER NOT NULL,
  last_seen INTEGER NOT NULL,
  entity_id INTEGER REFERENCES entity(id) ON DELETE SET NULL,
  link_level TEXT,
  link_reason TEXT
) STRICT;
CREATE INDEX source_record_entity ON source_record(entity_id);

CREATE TABLE field_override (
  entity_id INTEGER NOT NULL REFERENCES entity(id) ON DELETE CASCADE,
  field TEXT NOT NULL,
  value TEXT NOT NULL,
  set_at INTEGER NOT NULL,
  PRIMARY KEY (entity_id, field)
) STRICT, WITHOUT ROWID;

CREATE TABLE entity_tag (
  entity_id INTEGER NOT NULL REFERENCES entity(id) ON DELETE CASCADE,
  tag_id INTEGER NOT NULL REFERENCES tag(id) ON DELETE CASCADE,
  PRIMARY KEY (entity_id, tag_id)
) STRICT, WITHOUT ROWID;

CREATE TABLE custom_value (
  entity_id INTEGER NOT NULL REFERENCES entity(id) ON DELETE CASCADE,
  field_id INTEGER NOT NULL REFERENCES custom_field(id) ON DELETE CASCADE,
  value TEXT NOT NULL,
  PRIMARY KEY (entity_id, field_id)
) STRICT, WITHOUT ROWID;

CREATE TABLE interface (
  id INTEGER PRIMARY KEY,
  entity_id INTEGER NOT NULL REFERENCES entity(id) ON DELETE CASCADE,
  position INTEGER NOT NULL DEFAULT 0,
  name TEXT,
  mac TEXT,
  medium TEXT NOT NULL DEFAULT 'lan',
  uplink_entity_id INTEGER REFERENCES entity(id) ON DELETE SET NULL,
  uplink_detail TEXT,
  origin TEXT NOT NULL DEFAULT 'manual'
) STRICT;
CREATE INDEX interface_entity ON interface(entity_id);
CREATE INDEX interface_mac ON interface(mac);

CREATE TABLE network (
  id INTEGER PRIMARY KEY,
  routing_domain TEXT NOT NULL DEFAULT 'default',
  cidr TEXT NOT NULL,
  vlan INTEGER,
  name TEXT NOT NULL,
  description TEXT,
  gateway TEXT,
  origin TEXT NOT NULL DEFAULT 'manual',
  UNIQUE (routing_domain, cidr)
) STRICT;

CREATE TABLE ip_range (
  id INTEGER PRIMARY KEY,
  network_id INTEGER NOT NULL REFERENCES network(id) ON DELETE CASCADE,
  ip_from BLOB NOT NULL,
  ip_to BLOB NOT NULL,
  type TEXT NOT NULL CHECK (type IN ('dhcp','reserved')),
  label TEXT,
  origin TEXT NOT NULL DEFAULT 'manual'
) STRICT;
CREATE INDEX ip_range_network ON ip_range(network_id);

CREATE TABLE address (
  id INTEGER PRIMARY KEY,
  interface_id INTEGER NOT NULL REFERENCES interface(id) ON DELETE CASCADE,
  network_id INTEGER REFERENCES network(id) ON DELETE SET NULL,
  network_auto INTEGER NOT NULL DEFAULT 1,
  ip BLOB NOT NULL,
  scope TEXT NOT NULL DEFAULT 'lan',
  assignment TEXT NOT NULL DEFAULT 'unknown',
  state TEXT NOT NULL DEFAULT 'documented',
  first_seen INTEGER, last_seen INTEGER
) STRICT;
CREATE INDEX address_interface ON address(interface_id);

CREATE TABLE operation (
  id INTEGER PRIMARY KEY,
  type TEXT NOT NULL,
  at INTEGER NOT NULL,
  title TEXT NOT NULL,
  payload TEXT NOT NULL,
  undone_at INTEGER
) STRICT;

-- Der Verlauf überlebt gelöschte Einträge, deshalb steht der Name dabei.
CREATE TABLE change (
  id INTEGER PRIMARY KEY,
  at INTEGER NOT NULL,
  entity_id INTEGER REFERENCES entity(id) ON DELETE SET NULL,
  subject TEXT NOT NULL,
  kind TEXT NOT NULL,
  field TEXT,
  old TEXT, new TEXT,
  source TEXT NOT NULL DEFAULT 'manual',
  operation_id INTEGER REFERENCES operation(id) ON DELETE SET NULL
) STRICT;
CREATE INDEX change_at ON change(at);
CREATE INDEX change_entity ON change(entity_id, at);

CREATE TABLE saved_view (
  id INTEGER PRIMARY KEY,
  name TEXT NOT NULL UNIQUE COLLATE NOCASE,
  position INTEGER NOT NULL DEFAULT 0,
  config TEXT NOT NULL
) STRICT;
