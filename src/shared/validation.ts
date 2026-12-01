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

const RESERVED_EXTRA_BODY_KEYS = new Set([
  'model',
  'messages',
  'input',
  'instructions',
  'system',
  'stream',
  'tools',
  'max_tokens',
  'max_output_tokens',
  '__proto__',
  'constructor',
  'prototype',
])

export const extraBodySchema = z.record(z.string(), z.unknown()).superRefine((value, context) => {
  for (const key of Object.keys(value)) {
    if (!key.trim()) {
      context.addIssue({ code: 'custom', path: [key], message: 'Extra parameter keys cannot be blank' })
    } else if (RESERVED_EXTRA_BODY_KEYS.has(key)) {
      context.addIssue({ code: 'custom', path: [key], message: `Parameter '${key}' is managed by Inkdrift` })
    }
  }
  let serialized: string | undefined
  try {
    serialized = JSON.stringify(value)
  } catch {
    context.addIssue({ code: 'custom', message: 'Extra parameters must be JSON-serializable' })
  }
  if (serialized !== undefined && serialized.length > 32_768) {
    context.addIssue({ code: 'custom', message: 'Extra parameters must be 32 KB or smaller' })
  }
})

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
  reasoningEffort: z.enum(['none', 'minimal', 'low', 'medium', 'high', 'xhigh']).optional(),
  anthropicThinking: z.enum(['default', 'enabled', 'disabled']).optional(),
  thinkingBudgetTokens: z.number().int().min(1024).max(1_000_000).optional(),
  extraBody: extraBodySchema.optional(),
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
  if (input.providerType === 'anthropic' && input.anthropicThinking === 'enabled') {
    if (input.thinkingBudgetTokens === undefined) {
      context.addIssue({
        code: 'custom',
        path: ['thinkingBudgetTokens'],
        message: 'Thinking budget is required when extended thinking is enabled',
      })
    } else if (input.thinkingBudgetTokens >= input.maxOutputTokens) {
      context.addIssue({
        code: 'custom',
        path: ['thinkingBudgetTokens'],
        message: 'Thinking budget must be less than max output tokens',
      })
    }
  }
})

export const generationInputSchema = z.object({
  profileId: z.uuid(),
  prompt: promptSchema,
})
