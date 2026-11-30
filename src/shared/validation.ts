import { isIP } from 'node:net'
import { z } from 'zod'

export const runIdSchema = z.uuid()

export const promptSchema = z.string().trim().min(1, 'Prompt is required').max(100_000)

function isLoopbackHost(hostname: string): boolean {
  if (hostname === 'localhost') return true
  const normalized = hostname.startsWith('[') && hostname.endsWith(']') ? hostname.slice(1, -1) : hostname
  if (normalized === '::1') return true
  if (isIP(normalized) !== 4) return false
  return normalized.split('.')[0] === '127'
}

function safeBaseUrl(value: string): string {
  const url = new URL(value)
  const loopback = isLoopbackHost(url.hostname)
  if (!['https:', 'http:'].includes(url.protocol)) throw new Error('Base URL must use HTTP or HTTPS')
  if (url.protocol === 'http:' && !loopback) throw new Error('Remote providers must use HTTPS')
  if (url.username || url.password || url.search || url.hash) throw new Error('Base URL cannot contain credentials, query, or fragment')
  if (!url.hostname) throw new Error('Base URL must include a host')
  return value.replace(/\/+$/, '')
}

export const baseUrlSchema = z.string().trim().min(1).max(2_048).transform(safeBaseUrl)

export const profileInputSchema = z.object({
  id: z.uuid(),
  name: z.string().trim().min(1, 'Profile name is required').max(80),
  providerType: z.enum(['openai', 'anthropic']).default('openai'),
  apiRoute: z.enum(['auto', 'chat_completions', 'responses']).default('auto'),
  baseUrl: baseUrlSchema,
  modelId: z.string().trim().min(1, 'Model ID is required').max(160),
  timeoutMs: z.number().int().min(1_000).max(900_000),
  maxOutputTokens: z.number().int().min(256).max(1_000_000),
  temperature: z.number().min(0).max(2).optional(),
  topP: z.number().min(0).max(1).optional(),
  topK: z.number().int().min(1).optional(),
  apiKey: z.string().max(4_096).optional(),
  forkFromId: z.uuid().optional(),
}).superRefine((input, context) => {
  if (
    input.providerType === 'anthropic'
    && input.temperature !== undefined
    && input.temperature > 1
  ) {
    context.addIssue({
      code: 'custom',
      path: ['temperature'],
      message: 'Anthropic temperature must be between 0 and 1',
    })
  }
})

export const generationInputSchema = z.object({
  profileId: z.uuid(),
  prompt: promptSchema,
})
