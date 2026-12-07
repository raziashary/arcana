import { afterEach, describe, expect, it, vi } from 'vitest'
import { cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react'

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }))

import { invoke } from '@tauri-apps/api/core'
import PermissionDialog from './PermissionDialog'
import { useAgentStore } from '../../stores/agentStore'

describe('PermissionDialog', () => {
  afterEach(() => {
    cleanup()
    useAgentStore.setState({ pendingPermission: null })
  })

  it('hides standing approval for a one-call host installation', () => {
    useAgentStore.setState({
      pendingPermission: {
        callId: 'install-call',
        toolName: 'project_command',
        input: { intent: 'install' },
        description: 'install the selected project dependencies',
        allowAlways: false,
      },
    })

    render(<PermissionDialog />)

    expect(screen.getByText(/install the selected project dependencies/)).toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'Allow' })).toBeInTheDocument()
    expect(screen.queryByRole('button', { name: 'Allow Always' })).not.toBeInTheDocument()
  })

  it('preserves standing approval for effects that support it', () => {
    useAgentStore.setState({
      pendingPermission: {
        callId: 'build-call',
        toolName: 'project_command',
        input: { intent: 'build' },
        description: 'run a command on your machine',
        allowAlways: true,
      },
    })

    render(<PermissionDialog />)

    expect(screen.getByRole('button', { name: 'Allow Always' })).toBeInTheDocument()
  })

  it('keeps the next prompt when it arrives while the first answer is in flight', async () => {
    const prompt = (callId: string) => ({
      callId, toolName: 'create_task', input: { title: callId }, description: 'change the task board', allowAlways: false,
    })
    // The backend asks for the second call as soon as the first is answered,
    // before the frontend's invoke resolves.
    vi.mocked(invoke).mockImplementationOnce(async () => {
      useAgentStore.setState({ pendingPermission: prompt('second'), isStreaming: false })
    })
    useAgentStore.setState({ pendingPermission: prompt('first') })

    render(<PermissionDialog />)
    fireEvent.click(screen.getByRole('button', { name: 'Allow' }))

    await waitFor(() => expect(invoke).toHaveBeenCalledWith('respond_to_permission', { callId: 'first', response: 'allow' }))
    await waitFor(() => expect(useAgentStore.getState().pendingPermission?.callId).toBe('second'))
    expect(useAgentStore.getState().isStreaming).toBe(false)
  })

  it('clears the prompt it answered when nothing new arrived', async () => {
    vi.mocked(invoke).mockResolvedValueOnce(undefined)
    useAgentStore.setState({
      pendingPermission: { callId: 'only', toolName: 'edit_file', input: {}, description: 'modify files', allowAlways: false },
    })

    render(<PermissionDialog />)
    fireEvent.click(screen.getByRole('button', { name: 'Deny' }))

    await waitFor(() => expect(useAgentStore.getState().pendingPermission).toBeNull())
    expect(invoke).toHaveBeenCalledWith('respond_to_permission', { callId: 'only', response: 'deny' })
  })
})
