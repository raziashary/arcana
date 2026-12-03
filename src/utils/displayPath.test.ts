import { describe, expect, it } from 'vitest'
import { displayPath } from './displayPath'

describe('displayPath', () => {
  it('drops the extended-length prefix from a drive path', () => {
    expect(displayPath('\\\\?\\C:\\arcana\\src')).toBe('C:\\arcana\\src')
  })

  it('turns an extended-length network path back into a UNC path', () => {
    expect(displayPath('\\\\?\\UNC\\server\\share\\repo')).toBe('\\\\server\\share\\repo')
  })

  it('leaves an ordinary path, a POSIX path and an empty string alone', () => {
    expect(displayPath('C:\\arcana\\src')).toBe('C:\\arcana\\src')
    expect(displayPath('/home/dev/repo')).toBe('/home/dev/repo')
    expect(displayPath('')).toBe('')
  })
})
