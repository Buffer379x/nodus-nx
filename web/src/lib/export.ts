import { app } from './app.svelte';
import { qs } from './api';

const FORMATS: [string, string][] = [['xlsx', 'Excel (XLSX)'], ['csv', 'CSV'], ['json', 'JSON']];

/** Lädt eine Datei vom eigenen Server. Der Browser übernimmt Name und Speicherort. */
export function download(params: Record<string, any>) {
  const a = document.createElement('a');
  a.href = '/api/v1/export' + qs(params);
  a.download = '';
  a.click();
  app.say('Export wird geladen');
}

/** Ausgabe der aktuellen Ansicht. */
export function exportForm(view: { q: string; sort: string; desc: boolean; group: string }, columns: string[], total: number) {
  app.form = {
    title: 'Ansicht exportieren',
    text: `${total.toLocaleString('de-DE')} ${total === 1 ? 'Zeile' : 'Zeilen'} in der Reihenfolge der Liste. Die ganze Dokumentation steht unter Einstellungen, Export.`,
    fields: [
      { key: 'format', label: 'Format', type: 'select', options: FORMATS, value: 'xlsx' },
      { key: 'columns', label: 'Spalten', type: 'select', options: [['', 'alle'], ['view', 'nur die gezeigten']], value: '' },
    ],
    ok: 'Exportieren',
    submit: async (v) => download({ scope: 'view', format: v.format, ...view, ...(v.columns ? { columns: columns.join(',') } : {}) }),
  };
}
