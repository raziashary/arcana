// A path to show a person. Windows canonicalisation returns the extended-length
// form (`\\?\C:\work` or `\\?\UNC\server\share`), which is right for the code
// and noise on screen. Strip the prefix for display only; never for a path that
// is sent back to the host or compared.
const EXTENDED = '\\\\?\\'
const EXTENDED_UNC = '\\\\?\\UNC\\'

export function displayPath(path: string): string {
  if (path.startsWith(EXTENDED_UNC)) return '\\\\' + path.slice(EXTENDED_UNC.length)
  if (path.startsWith(EXTENDED)) return path.slice(EXTENDED.length)
  return path
}
