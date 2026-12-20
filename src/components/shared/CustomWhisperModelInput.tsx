import { useEffect, useRef, useState } from 'react'
import { useTranslation } from 'react-i18next'
import { RefreshCw } from 'lucide-react'
import { CUSTOM_WHISPER_PROVIDER } from '../../lib/constants'
import { fetchSttModels } from '../../lib/tauri'
import { useAppStore } from '../../stores/appStore'
import { SettingsControlGroup } from '../Settings/shared/SettingsRow'
import { ModelInput } from './ModelInput'

interface Props {
  apiKey: string
  onChange: (model: string) => void
  onboarding?: boolean
}

export function CustomWhisperModelInput({ apiKey, onChange, onboarding = false }: Props) {
  const { t } = useTranslation()
  const {
    stt_custom_api_key: configuredKey,
    stt_custom_base_url: baseUrl,
    stt_custom_model: model,
  } = useAppStore((s) => s.config)
  const [models, setModels] = useState<string[] | null>(null)
  const [status, setStatus] = useState<'idle' | 'loading' | 'error'>('idle')
  const [openRequest, setOpenRequest] = useState(0)
  const requestId = useRef(0)
  const loading = status === 'loading'

  useEffect(() => {
    setModels(null)
    setStatus('idle')
    return () => {
      requestId.current += 1
    }
  }, [apiKey, baseUrl, configuredKey])

  const isCurrentEndpoint = () => {
    const current = useAppStore.getState().config
    return (
      current.stt_provider === CUSTOM_WHISPER_PROVIDER &&
      current.stt_custom_base_url === baseUrl &&
      current.stt_custom_api_key === configuredKey
    )
  }

  const fetchModels = async () => {
    if (!baseUrl.trim() || loading || !isCurrentEndpoint()) return
    const id = ++requestId.current
    setStatus('loading')
    try {
      const list = await fetchSttModels(apiKey, baseUrl.trim())
      if (id !== requestId.current || !isCurrentEndpoint()) return
      setModels(list)
      setStatus('idle')
      if (list.length) setOpenRequest(id)
    } catch {
      if (id === requestId.current && isCurrentEndpoint()) setStatus('error')
    }
  }

  const title = t(onboarding ? 'onboarding.llm.fetchModelsTitle' : 'settings.fetchModels')
  const button = (
    <button
      type="button"
      onClick={fetchModels}
      disabled={!baseUrl.trim() || loading}
      className="btn-outline grid h-10 w-10 shrink-0 cursor-pointer place-items-center text-text-secondary disabled:cursor-not-allowed disabled:opacity-40"
      title={title}
      aria-label={title}
    >
      <RefreshCw size={14} className={loading ? 'animate-spin' : ''} />
    </button>
  )
  const input = (
    <ModelInput
      label={t(onboarding ? 'onboarding.llm.modelLabel' : 'settings.customSttModel')}
      value={model}
      models={models ?? []}
      openRequest={openRequest}
      onChange={onChange}
      placeholder={onboarding ? undefined : t('settings.customSttModelPlaceholder')}
    />
  )
  return (
    <>
      {onboarding ? (
        <div className="flex gap-2">
          {input}
          {button}
        </div>
      ) : (
        <SettingsControlGroup action={button}>{input}</SettingsControlGroup>
      )}
      {status === 'error' && (
        <p role="alert" className="mt-1 text-[12px] text-error">
          {t('settings.connectionFailed')}
        </p>
      )}
      {status === 'idle' && models && (
        <p role="status" className="mt-1 text-[11px] text-text-tertiary">
          {t('settings.modelsAvailable', { count: models.length })}
        </p>
      )}
    </>
  )
}
