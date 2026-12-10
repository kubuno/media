import { useQuery } from '@tanstack/react-query'
import { api } from '@kubuno/sdk'
import { FlaskConical } from 'lucide-react'

/**
 * Demo mode, as reported by the media server (`GET /media/settings`). The server
 * is the source of truth: the core hands it `KUBUNO_DEMO_MODE` when the whole
 * instance is a public demo. In the demo no web radio / IPTV stream is proxied
 * and no metadata provider is queried.
 */
export function useMediaDemo(): boolean {
  const { data } = useQuery({
    queryKey: ['media-module-info'],
    queryFn: () => api.get<{ demo?: boolean }>('/media/settings').then(r => r.data),
    staleTime: Infinity,
  })
  return data?.demo === true
}

/** Short explanation shown where an external connection would normally be offered. */
export function DemoNotice({ children }: { children: React.ReactNode }) {
  return (
    <div className="flex items-start gap-2 rounded-lg border border-white/20 bg-white/10 px-3 py-2 text-sm text-white/80">
      <FlaskConical size={16} className="mt-0.5 flex-shrink-0" />
      <p className="text-xs leading-relaxed">{children}</p>
    </div>
  )
}
