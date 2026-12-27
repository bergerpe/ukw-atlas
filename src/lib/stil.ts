// Kartenstil: Relief unten, darauf die Abdeckung, darüber Gewässer, Straßen, Orte und Gipfel.
import type { ExpressionSpecification, StyleSpecification } from 'maplibre-gl';
import { verlauf } from './rand';

// Die Kachelbilder sind voll deckend, durchsichtig macht sie erst die Ebene (DECKUNG): Firefox gibt halbdurchsichtige Bilder
// ohne Vorabmultiplikation an WebGL weiter, die Farben werden dort sonst grell und fleckig.
export const FARBEN = { 1: [245, 154, 200, 255], 2: [214, 18, 126, 255], 3: [107, 10, 69, 255] } as const;
const DECKUNG = .4;
/** Punkte auf der Karte und im Link-Profil, immer mit weißem Rand */
export const PUNKTE = { relais: '#13242e', ort: '#1579ff', gegen: '#e06a00', zeiger: '#13242e' } as const;
export const FARBTABELLE = [[0, 0, 0, 0], FARBEN[1], FARBEN[2], FARBEN[3]] as const;
const TINTE = '#13242e', HOF = 'rgba(255,255,255,0.92)', NORMAL = ['Noto Sans Regular'], FETT = ['Noto Sans Medium'];
const zoom = (...p: number[]): ExpressionSpecification => ['interpolate', ['exponential', 1.5], ['zoom'], ...p] as unknown as ExpressionSpecification;

export function stil(basis: string): StyleSpecification {
  const strasse = (id: string, kinds: string[], farbe: string, breite: ExpressionSpecification, minzoom: number, rand = '#8d8574') => [
    { id: `${id}-rand`, type: 'line' as const, source: 'karte', 'source-layer': 'roads', minzoom, filter: ['in', ['get', 'kind'], ['literal', kinds]] as unknown as ExpressionSpecification, layout: { 'line-cap': 'round' as const, 'line-join': 'round' as const }, paint: { 'line-color': rand, 'line-width': ['+', 1.4, 0] as unknown as ExpressionSpecification, 'line-gap-width': breite, 'line-opacity': .75 } },
    { id, type: 'line' as const, source: 'karte', 'source-layer': 'roads', minzoom, filter: ['in', ['get', 'kind'], ['literal', kinds]] as unknown as ExpressionSpecification, layout: { 'line-cap': 'round' as const, 'line-join': 'round' as const }, paint: { 'line-color': farbe, 'line-width': breite } }];
  // helle Unterlage, damit die Grenze auch auf dunkler Abdeckung zu sehen ist
  const grenze = (id: string, kind: string, breite: ExpressionSpecification, striche?: number[]) => {
    const f = { type: 'line' as const, source: 'karte', 'source-layer': 'boundaries', filter: ['==', ['get', 'kind'], kind] as unknown as ExpressionSpecification };
    return [{ id: `grenze-${id}-hof`, ...f, layout: { 'line-join': 'round' as const }, paint: { 'line-color': '#fff', 'line-width': 1.6, 'line-gap-width': breite, 'line-opacity': .7 } },
      { id: `grenze-${id}`, ...f, layout: { 'line-join': 'round' as const }, paint: { 'line-color': '#3b1d63', 'line-width': breite, ...(striche ? { 'line-dasharray': striche } : {}) } }];
  };
  return {
    version: 8, glyphs: `${basis}schrift/{fontstack}/{range}.pbf`,
    sources: {
      relief: { type: 'raster', tiles: ['pm://relief/{z}/{x}/{y}'], tileSize: 256, minzoom: 6, maxzoom: 12, attribution: '© BEV, ESA WorldCover, Copernicus' },
      karte: { type: 'vector', tiles: ['pm://karte/{z}/{x}/{y}'], minzoom: 0, maxzoom: 12, attribution: '<a href="https://www.openstreetmap.org/copyright">© OpenStreetMap</a>' },
      abdeckung: { type: 'raster', tiles: ['abd://0/{z}/{x}/{y}'], tileSize: 256, minzoom: 7, maxzoom: 11, attribution: 'Relais © <a href="https://repeater.oevsv.at">ÖVSV</a>' },
      relais: { type: 'geojson', data: { type: 'FeatureCollection', features: [] } },
      sota: { type: 'geojson', data: { type: 'FeatureCollection', features: [] } },
      verlauf: { type: 'geojson', data: verlauf() },
      punkt: { type: 'geojson', data: { type: 'FeatureCollection', features: [] } },
    },
    layers: [
      { id: 'grund', type: 'background', paint: { 'background-color': '#e6e3d8' } },
      { id: 'relief', type: 'raster', source: 'relief', paint: { 'raster-fade-duration': 0 } },
      { id: 'abdeckung', type: 'raster', source: 'abdeckung', paint: { 'raster-opacity': DECKUNG, 'raster-fade-duration': 0, 'raster-resampling': 'linear' } },
      { id: 'wasser', type: 'fill', source: 'karte', 'source-layer': 'water', filter: ['==', ['geometry-type'], 'Polygon'], paint: { 'fill-color': '#8fc1dd', 'fill-opacity': .8 } },
      { id: 'fluss', type: 'line', source: 'karte', 'source-layer': 'water', filter: ['==', ['geometry-type'], 'LineString'], paint: { 'line-color': '#5b9dc4', 'line-width': zoom(8, .5, 12, 1.6, 15, 4) } },
      { id: 'bahn', type: 'line', source: 'karte', 'source-layer': 'roads', minzoom: 10, filter: ['==', ['get', 'kind'], 'rail'], paint: { 'line-color': '#6d6a66', 'line-width': 1, 'line-dasharray': [4, 2] } },
      { id: 'seilbahn', type: 'line', source: 'karte', 'source-layer': 'roads', minzoom: 11, filter: ['==', ['get', 'kind'], 'aerialway'], paint: { 'line-color': '#444', 'line-width': 1 } },
      ...strasse('neben', ['minor_road'], '#ffffff', zoom(12, .6, 15, 4), 12),
      ...strasse('haupt', ['major_road'], '#fff6d6', zoom(9, .6, 12, 1.8, 15, 6), 9),
      ...strasse('auto', ['highway'], '#ffc46b', zoom(6, .8, 10, 2, 15, 8), 6, '#a5702a'),
      ...grenze('land', 'region', zoom(6, 1.1, 10, 1.8, 14, 3), [4, 2.5]),
      ...grenze('staat', 'country', zoom(6, 2, 10, 3.2, 14, 5)),
      { id: 'gipfel', type: 'symbol', source: 'karte', 'source-layer': 'gipfel', minzoom: 8, layout: { 'icon-image': 'gipfel', 'text-field': ['format', ['get', 'name'], {}, '\n', {}, ['to-string', ['get', 'hoehe']], { 'font-scale': .9 }], 'text-anchor': 'top', 'text-offset': [0, .4], 'text-optional': false, 'text-font': NORMAL, 'text-size': zoom(8, 11, 13, 13), 'text-max-width': 7, 'text-line-height': 1.1, 'symbol-sort-key': ['-', ['get', 'frei']] }, paint: { 'text-color': '#5d3d1e', 'text-halo-color': HOF, 'text-halo-width': 1.4 } },
      { id: 'ort', type: 'symbol', source: 'karte', 'source-layer': 'places', filter: ['<=', ['coalesce', ['get', 'min_zoom'], 0], ['+', ['zoom'], 1]] as unknown as ExpressionSpecification, layout: { 'text-field': ['get', 'name'], 'text-font': ['case', ['>=', ['coalesce', ['get', 'population_rank'], 0], 8], ['literal', FETT], ['literal', NORMAL]] as unknown as ExpressionSpecification, 'text-size': ['interpolate', ['linear'], ['coalesce', ['get', 'population_rank'], 0], 2, 12, 8, 14, 13, 18], 'text-max-width': 8, 'symbol-sort-key': ['-', ['coalesce', ['get', 'population_rank'], 0]] }, paint: { 'text-color': TINTE, 'text-halo-color': HOF, 'text-halo-width': 1.6 } },
      { id: 'verlauf', type: 'fill', source: 'verlauf', paint: { 'fill-color': '#e6e3d8', 'fill-opacity': ['get', 'deckung'], 'fill-antialias': false } },
      { id: 'sota', type: 'symbol', source: 'sota', layout: { visibility: 'none', 'icon-image': 'sota', 'icon-size': zoom(6, .3, 9, .55, 11.5, 1), 'icon-allow-overlap': true, 'text-field': ['step', ['zoom'], '', 10, ['format', ['get', 'name'], {}, '\n', {}, ['get', 'text'], { 'font-scale': .9 }]], 'text-optional': true, 'text-anchor': 'top', 'text-offset': [0, .7], 'text-font': FETT, 'text-size': 13, 'text-max-width': 9, 'symbol-sort-key': ['-', ['get', 'hoehe']] }, paint: { 'text-color': '#0b4f8a', 'text-halo-color': HOF, 'text-halo-width': 1.8 } },
      { id: 'strahl', type: 'line', source: 'punkt', filter: ['==', ['geometry-type'], 'LineString'], paint: { 'line-color': ['get', 'farbe'], 'line-width': 2.5, 'line-opacity': .9 } },
      { id: 'relais-kreis', type: 'circle', source: 'relais', paint: { 'circle-radius': zoom(6, 3.5, 10, 7, 14, 10), 'circle-color': ['case', ['get', 'an'], PUNKTE.relais, '#8b979c'], 'circle-stroke-color': '#fff', 'circle-stroke-width': 1.8 } },
      { id: 'relais-name', type: 'symbol', source: 'relais', minzoom: 8, layout: { 'text-field': ['get', 'name'], 'text-font': FETT, 'text-size': 13, 'text-anchor': 'left', 'text-offset': [.9, 0], 'text-max-width': 12 }, paint: { 'text-color': TINTE, 'text-halo-color': HOF, 'text-halo-width': 2 } },
      { id: 'standort', type: 'circle', source: 'punkt', filter: ['==', ['geometry-type'], 'Point'], paint: { 'circle-radius': 9, 'circle-color': ['coalesce', ['get', 'farbe'], PUNKTE.ort], 'circle-stroke-color': '#fff', 'circle-stroke-width': 3 } },
    ],
  };
}
