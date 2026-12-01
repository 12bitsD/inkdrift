import { spawnSync } from 'node:child_process'
import { join } from 'node:path'

export default async function adhocSignMac(context) {
  if (context.electronPlatformName !== 'darwin' || process.platform !== 'darwin') return
  if (process.env.CSC_LINK || process.env.CSC_NAME) return
  const appPath = join(context.appOutDir, `${context.packager.appInfo.productFilename}.app`)
  const result = spawnSync('codesign', ['--force', '--deep', '--sign', '-', appPath], { stdio: 'inherit' })
  if (result.error) throw result.error
  if (result.status !== 0) process.exit(result.status ?? 1)
}
