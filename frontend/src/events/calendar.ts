import { saveFile } from '../browser'
import { modes, type EventDetail } from './model'
import { presets } from '../rules/types'

// RFC 5545 sections 3.1 and 3.3.11. The space on continuation lines counts
// towards 75 octets, and a UTF-8 character must remain intact.
function fold(line: string) {
  const encoder = new TextEncoder()
  let out = ''
  let length = 0
  for (const character of line) {
    const size = encoder.encode(character).length
    if (length + size > 75) {
      out += '\r\n '
      length = 1
    }
    out += character
    length += size
  }
  return out
}

function text(value: string) {
  return value
    .replace(/[\x00-\x08\x0b\x0c\x0e-\x1f\x7f]/g, '')
    .replaceAll('\\', '\\\\')
    .replace(/\r\n|\n|\r/g, '\\n')
    .replace(/[;,]/g, '\\$&')
}
function utc(timestamp: number) {
  return new Date(timestamp)
    .toISOString()
    .replace(/[-:]/g, '')
    .replace(/\.\d+Z$/, 'Z')
}

type Schedule = Pick<
  EventDetail,
  'name' | 'start' | 'mode' | 'preset' | 'onsite' | 'venue' | 'id' | 'about'
> &
  Partial<Pick<EventDetail, 'customName' | 'target'>>

export function calendar(event: Schedule, origin: string, now = Date.now()) {
  const url = new URL('/#/events/' + encodeURIComponent(event.id), origin)
  const description = [
    modes[event.mode] +
      ' ・ ' +
      (event.customName ?? presets[event.preset]) +
      (event.target ? ' ・ ' + event.target + '本先取' : ''),
    event.about,
    url.href,
  ]
    .filter(Boolean)
    .join('\n')
  // The tournament only has a published start. Do not invent an end time,
  // attendee list, reminder or invitation.
  return [
    'BEGIN:VCALENDAR',
    'VERSION:2.0',
    'PRODID:-//QK++//Tournament//JA',
    'BEGIN:VEVENT',
    'UID:' + encodeURIComponent(event.id) + '@' + url.host,
    'DTSTAMP:' + utc(now),
    'DTSTART:' + utc(event.start),
    'SUMMARY:' + text(event.name),
    'LOCATION:' + text(event.onsite ? event.venue || '対面' : 'オンライン'),
    'DESCRIPTION:' + text(description),
    'URL:' + url.href,
    'END:VEVENT',
    'END:VCALENDAR',
    '',
  ]
    .map(fold)
    .join('\r\n')
}

export function downloadCalendar(event: Schedule) {
  const data = new Blob([calendar(event, location.origin)], { type: 'text/calendar;charset=utf-8' })
  saveFile(data, 'qkpp-' + event.id + '.ics')
}
