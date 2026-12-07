import { afterEach, describe, expect, it, vi } from 'vitest'
import { cleanup, render } from '@testing-library/react'

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }))

import MessageBubble from './MessageBubble'
import type { ChatMessage } from '../../stores/agentStore'

function assistant(content: string): ChatMessage {
  return { id: 'm1', role: 'assistant', content, toolCalls: [], timestamp: 0 } as unknown as ChatMessage
}

describe('MessageBubble markdown', () => {
  afterEach(cleanup)

  it('keeps inline code inside the sentence instead of drawing a block', () => {
    const { container } = render(
      <MessageBubble message={assistant('I will add `top` after `frequencies`.')} isLast streaming={false} />,
    )
    const codes = [...container.querySelectorAll('code')].map(c => c.textContent)
    expect(codes).toEqual(['top', 'frequencies'])
    expect(container.querySelector('pre')).toBeNull()
    expect(container.querySelector('p')?.textContent).toBe('I will add top after frequencies.')
  })

  it('draws a fenced block once, as a single pre with its language class', () => {
    const { container } = render(
      <MessageBubble message={assistant('Run:\n\n```rust\nfn main() {}\n```\n')} isLast streaming={false} />,
    )
    const pres = container.querySelectorAll('pre')
    expect(pres).toHaveLength(1)
    expect(pres[0].querySelector('code')?.className).toContain('language-rust')
    expect(pres[0].querySelectorAll('pre')).toHaveLength(0)
  })

  it('draws a fenced block without a language as a block too', () => {
    const { container } = render(
      <MessageBubble message={assistant('```\ncargo test\n```')} isLast streaming={false} />,
    )
    expect(container.querySelectorAll('pre')).toHaveLength(1)
    expect(container.querySelector('pre code')?.textContent).toBe('cargo test\n')
  })
})
