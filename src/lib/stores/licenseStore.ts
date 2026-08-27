import { writable, derived, get } from 'svelte/store'
import { invoke } from '@tauri-apps/api/core'

export interface LicenseStatus {
  valid: boolean
  license_type: 'trial' | 'perpetual' | 'subscription' | null
  expires_at: string | null
  days_remaining: number | null
  trial_available: boolean
}

export const licenseStatus = writable<LicenseStatus>({
  valid: false,
  license_type: null,
  expires_at: null,
  days_remaining: null,
  trial_available: true,
})

export const licenseLoaded = writable(false)

export const isLicenseValid = derived(licenseStatus, $s => $s.valid)
export const isTrialAvailable = derived(licenseStatus, $s => !$s.valid && $s.trial_available)
export const isExpired = derived(licenseStatus, $s => $s.valid && $s.license_type === 'subscription' && $s.days_remaining !== null && $s.days_remaining <= 0)
export const isExpiringSoon = derived(licenseStatus, $s => $s.valid && $s.days_remaining !== null && $s.days_remaining <= 7 && $s.days_remaining > 0)

// Fase 4 — Control de acceso
// hasFullAccess: licencia válida (perpetua, suscripción activa o trial activo)
export const hasFullAccess = derived(licenseStatus, $s => $s.valid)
// isBlocked: licencia expirada (suscripción o trial) → acceso bloqueado
export const isBlocked = derived(licenseStatus, $s => !$s.valid && ($s.license_type === 'subscription' || $s.license_type === 'trial'))

export async function refreshLicense() {
  try {
    const status = await invoke<LicenseStatus>('check_license')
    licenseStatus.set(status)
  } catch (e) {
    console.error('Error checking license:', e)
  } finally {
    licenseLoaded.set(true)
  }
}

export async function activateLicense(key: string): Promise<{ success: boolean; message: string }> {
  try {
    const result = await invoke<[boolean, string]>('activate_license', { key })
    await refreshLicense()
    return { success: result[0], message: result[1] }
  } catch (e) {
    return { success: false, message: String(e) }
  }
}

export async function deactivateLicense(): Promise<void> {
  try {
    await invoke('deactivate_license')
    await refreshLicense()
  } catch (e) {
    console.error('Error deactivating license:', e)
  }
}

export async function startTrial(): Promise<{ success: boolean; message: string }> {
  try {
    const result = await invoke<[boolean, string]>('start_trial')
    await refreshLicense()
    return { success: result[0], message: result[1] }
  } catch (e) {
    return { success: false, message: String(e) }
  }
}
