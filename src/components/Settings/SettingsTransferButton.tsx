import { useState, type FormEvent } from 'react'
import { useTranslation } from 'react-i18next'
import { invoke } from '@tauri-apps/api/core'
import { Download, Upload } from 'lucide-react'
import { flushCredentialSaves } from '../../hooks/useProviderCredential'
import { saveOnboardingCompleted } from '../../lib/tauri'
import { useAppStore } from '../../stores/appStore'
import { Modal } from '../shared/Modal'
import { FOOTER_BUTTON } from '../shared/ConfirmDeleteDialog'
import { toast } from '../toast-service'
import { enqueueConfigSave } from './shared/useAutoSaveConfig'
import { SettingsNotice } from './shared/SettingsRow'

const transferErrors = [
  'invalid_password',
  'invalid_file',
  'io',
  'credentials',
  'busy',
  'restore',
  'unsupported',
]

type Props = { mode: 'import' | 'export'; onboarding?: boolean }

export function SettingsTransferButton(props: Props) {
  const { t } = useTranslation()
  const [open, setOpen] = useState(false)
  const Icon = props.mode === 'export' ? Download : Upload
  return (
    <>
      <button
        type="button"
        aria-haspopup="dialog"
        onClick={() => setOpen(true)}
        className="btn-outline flex h-9 cursor-pointer items-center gap-1.5 px-3 text-[13px]"
      >
        <Icon size={15} aria-hidden="true" />
        {t(`settingsTransfer.${props.mode}`)}
      </button>
      {open && <TransferDialog {...props} onClose={() => setOpen(false)} />}
    </>
  )
}

function TransferDialog({ mode, onboarding, onClose }: Props & { onClose: () => void }) {
  const { t } = useTranslation()
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState('')
  const [result, setResult] = useState('')
  const exporting = mode === 'export'
  const title = t(`settingsTransfer.${mode}`)

  async function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault()
    if (busy) return
    const form = new FormData(event.currentTarget)
    const password = String(form.get('password') ?? '')
    if ([...password].length < 8) return setError('settingsTransfer.invalid_password')
    if (exporting && form.get('confirm') !== password) return setError('settingsTransfer.mismatch')

    setBusy(true)
    setError('')
    try {
      if (!(await flushCredentialSaves())) return setError('settingsTransfer.credentials')
      // The welcome screen has only a setup draft. Never save it over the backup.
      if (!onboarding && !(await enqueueConfigSave())) return setError('common.saveFailed')
      const command = exporting ? 'export_local_settings' : 'import_local_settings'
      const completed = await invoke<boolean>(command, { password })
      if (!completed) return onClose()
      if (exporting) {
        toast(t('settingsTransfer.exported'), 'success')
        return onClose()
      }

      // Block delayed and unmount autosaves until the window loads the imported config.
      useAppStore.setState({ savedConfig: null })
      if (onboarding) {
        try {
          await saveOnboardingCompleted()
        } catch {
          return setResult('onboardingFailed')
        }
      }
      setResult('imported')
    } catch (cause) {
      if (cause === 'rollback') {
        useAppStore.setState({ savedConfig: null })
        return setResult('rollback')
      }
      const code = typeof cause === 'string' && transferErrors.includes(cause) ? cause : 'failed'
      setError(`settingsTransfer.${code}`)
    } finally {
      setBusy(false)
    }
  }

  if (result) {
    return (
      <Modal
        key="result"
        title={title}
        onClose={() => window.location.reload()}
        closeOnBackdrop={false}
      >
        <p role="status" className="text-[14px] leading-5 text-text-secondary">
          {t(`settingsTransfer.${result}`)} {t('settingsTransfer.restart')}
        </p>
        <div className="mt-5 flex justify-end">
          <button
            type="button"
            data-autofocus
            onClick={() => window.location.reload()}
            className={`btn-primary ${FOOTER_BUTTON}`}
          >
            {t('settingsTransfer.reload')}
          </button>
        </div>
      </Modal>
    )
  }

  return (
    <Modal title={title} onClose={onClose} dismissible={!busy} closeOnBackdrop={false}>
      <form onSubmit={submit} aria-busy={busy} className="space-y-4 text-[14px] leading-5">
        <p className="text-text-secondary">{t('settingsTransfer.scope')}</p>
        {exporting ? (
          <SettingsNotice>{t('settingsTransfer.remember')}</SettingsNotice>
        ) : (
          <SettingsNotice>
            {t('settingsTransfer.warning')} {t('settingsTransfer.restart')}
            <span className="mt-1 block">{t('settingsTransfer.localhost')}</span>
          </SettingsNotice>
        )}
        <label className="block">
          {t('settingsTransfer.password')}
          <input
            data-autofocus
            name="password"
            type="password"
            autoComplete="off"
            disabled={busy}
            className="field-control mt-1.5"
          />
        </label>
        {exporting && (
          <label className="block">
            {t('settingsTransfer.confirm')}
            <input
              name="confirm"
              type="password"
              autoComplete="off"
              disabled={busy}
              className="field-control mt-1.5"
            />
          </label>
        )}
        {error && (
          <p role="alert" className="text-[13px] text-error">
            {t(error)}
          </p>
        )}
        <div className="flex flex-wrap justify-end gap-2 pt-1">
          <button
            type="button"
            onClick={onClose}
            disabled={busy}
            className={`btn-outline ${FOOTER_BUTTON}`}
          >
            {t('common.cancel')}
          </button>
          <button type="submit" disabled={busy} className={`btn-primary ${FOOTER_BUTTON}`}>
            {busy ? t('common.loading') : title}
          </button>
        </div>
      </form>
    </Modal>
  )
}
