import { app } from './app.svelte';
import { get, post } from './api';
import { FIELD } from './format';
import type { Entity, Ref } from './types';

const undo = (op: number) => () => app.run(() => post(`/operations/${op}/undo`), 'Rückgängig gemacht');

/** Erst das Gegenstück wählen, dann über Felder entscheiden, die bei beiden von Hand verschieden sind. */
export async function mergeForm(e: Entity) {
  const list = await app.run(() => get<{ rows: (Ref & { ip: string | null })[] }>('/entities?sort=name'));
  if (!list) return;
  const others = list.rows.filter((x) => x.id !== e.id), label = (x: Ref) => (x.ip ? `${x.name} (${x.ip})` : x.name);
  app.form = {
    title: `${e.name} zusammenführen`, text: `Der gewählte Eintrag geht in „${e.name}“ auf, mit seinen Schnittstellen, Schlagwörtern und Datensätzen. Das lässt sich rückgängig machen.`,
    fields: [{ key: 'from', label: 'Gehört zu demselben Gerät', required: true, list: others.map(label), hint: 'Namen oder Adresse eingeben und auswählen' }], ok: 'Weiter',
    submit: async (v) => {
      const from = others.find((x) => label(x) === v.from) ?? others.find((x) => x.name === v.from);
      if (!from) throw new Error('Bitte einen Eintrag aus der Liste wählen.');
      const { clashes } = await get<{ clashes: { field: string; from: string | null; into: string | null }[] }>(`/entities/${e.id}/merge?from=${from.id}`);
      const go = async (take: string[]) => {
        const r = await post<{ operation: number }>(`/entities/${e.id}/merge`, { from: from.id, take });
        app.say(`${from.name} in ${e.name} zusammengeführt`, '', undo(r.operation));
        app.go('geraet/' + e.id);
      };
      if (!clashes.length) return go([]);
      setTimeout(() => (app.form = {
        title: 'Welcher Wert gilt?', text: 'Diese Felder sind bei beiden von Hand gesetzt.',
        fields: clashes.map((c) => ({ key: c.field, label: FIELD[c.field] ?? c.field, type: 'select', value: 'into', options: [['into', c.into ?? 'leer'], ['from', c.from ?? 'leer']] as [string, string][] })),
        ok: 'Zusammenführen', submit: (w) => go(clashes.map((c) => c.field).filter((f) => w[f] === 'from')),
      }));
    },
  };
}

export const split = (id: number, name: string, record: number) => app.confirm('Datensatz lösen', `„${name}“ bekommt einen eigenen Eintrag und wird künftig nicht mehr hier zugeordnet. Das lässt sich rückgängig machen.`, 'Lösen', async () => {
  const r = await post<{ entity: number; operation: number }>(`/records/${record}/split`);
  app.say(`${name} ist jetzt ein eigener Eintrag`, '', undo(r.operation));
});
