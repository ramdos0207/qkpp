// Only explicitly listed features are available. The same names are used in hash routes.
export function parseFeatures(value = '') {
  const enabled = new Set(value.split(',').map((key) => key.trim()))
  return {
    stats: enabled.has('stats'),
    learn: enabled.has('learn'),
    events: enabled.has('events'),
    clubs: enabled.has('clubs'),
  }
}

// Vite also imports parseFeatures when generating the web app manifest.
export const features = parseFeatures(import.meta.env?.VITE_FEATURES)

export function pageEnabled(path: string, flags = features) {
  return routeEnabled(path.replace(/^\/?#?\/?/, '').split('/', 4), flags)
}

export function routeEnabled([section, tab, event, table]: string[], flags = features) {
  if (section === 'learn')
    return (
      flags.learn &&
      (!tab || ['tutorial', 'puzzles', 'editor', 'solo', 'time', 'daily'].includes(tab))
    )
  if (section === 'math' && tab === 'live' && event && table) return flags.events
  if (section === 'guide' && tab === 'book') return flags.stats
  return !Object.hasOwn(flags, section) || flags[section as keyof typeof flags]
}

export function noticeEnabled(kind: string, path = '') {
  if (kind === 'event' && !features.events) return false
  if (kind === 'club' && !features.clubs) return false
  return pageEnabled(path)
}
