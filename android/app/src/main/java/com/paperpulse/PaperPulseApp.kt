package com.paperpulse

import android.app.Application
import com.paperpulse.data.local.AuthTokenStore
import com.paperpulse.data.local.PaperPulseDatabase
import com.paperpulse.data.local.SettingsStore
import com.paperpulse.data.remote.PaperPulseApi
import com.paperpulse.data.repository.OfflineFirstPaperRepository
import com.paperpulse.domain.repository.PaperRepository

class PaperPulseApp : Application() {
    lateinit var settingsStore: SettingsStore
        private set

    lateinit var authTokenStore: AuthTokenStore
        private set

    lateinit var api: PaperPulseApi
        private set

    lateinit var repository: PaperRepository
        private set

    override fun onCreate() {
        super.onCreate()
        settingsStore = SettingsStore(this)
        authTokenStore = AuthTokenStore(this)
        val db = PaperPulseDatabase.getInstance(this)
        api = PaperPulseApi(
            baseUrlProvider = { settingsStore.current().backendBaseUrl },
            accessTokenProvider = { authTokenStore.current()?.accessToken },
            devUserIdProvider = {
                if (BuildConfig.DEV_BYPASS_AUTH) settingsStore.current().devUserId else null
            }
        )
        repository = OfflineFirstPaperRepository(
            context = this,
            dao = db.dao(),
            api = api,
            settingsStore = settingsStore
        )
    }
}
