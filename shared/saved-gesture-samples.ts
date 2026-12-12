import type { AppSettings } from '../apps/desktop/src/types';

// Persisted valid trajectories are data, not fresh drawing input. Repeated
// interpolation rounds their corners and creates false sync changes.
export function retainSavedGestureSamples(normalized: AppSettings, value: unknown): AppSettings {
  const gestures=(value as AppSettings | null)?.mouseGestures?.gestures;
  if(Array.isArray(gestures))for(const target of normalized.mouseGestures.gestures){
    const raw=gestures.find(g=>g&&typeof g==='object'&&g.id===target.id)?.samples;
    if(!Array.isArray(raw)||raw.length>8||raw.length!==target.samples.length)continue;
    const valid=raw.every(sample=>Array.isArray(sample)&&sample.length>=2&&sample.length<=64&&sample.every(p=>p&&typeof p==='object'&&Object.keys(p).sort().join(',')==='x,y'&&typeof p.x==='number'&&Number.isFinite(p.x)&&p.x>=0&&p.x<=1&&typeof p.y==='number'&&Number.isFinite(p.y)&&p.y>=0&&p.y<=1)&&sample.some(p=>p.x!==sample[0].x||p.y!==sample[0].y));
    if(valid)target.samples=structuredClone(raw);
  }
  return normalized;
}
