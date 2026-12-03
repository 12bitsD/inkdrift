import { describe, expect, it } from 'vitest'
import { errorMessage } from '../errors'

describe('errorMessage', () => {
  it('surfaces string rejections from Tauri invoke', () => {
    expect(errorMessage('settings.json is not valid', 'Could not save profile'))
      .toBe('settings.json is not valid')
  })

  it('uses Error.message for Error instances', () => {
    expect(errorMessage(new Error('bad JSON'), 'fallback')).toBe('bad JSON')
  })

  it('falls back for empty or non-error values', () => {
    expect(errorMessage('', 'fallback')).toBe('fallback')
    expect(errorMessage(undefined, 'fallback')).toBe('fallback')
    expect(errorMessage({ code: 1 }, 'fallback')).toBe('fallback')
  })
})
