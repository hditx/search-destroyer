package com.paperpulse.data.local

import android.content.Context
import androidx.datastore.preferences.core.edit
import androidx.datastore.preferences.core.stringPreferencesKey
import androidx.datastore.preferences.preferencesDataStore
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.flow.map

private val Context.authDataStore by preferencesDataStore(name = "paperpulse_auth")

data class AuthSession(
    val accessToken: String,
    val refreshToken: String,
    val userId: String,
    val email: String,
    val displayName: String
)

class AuthTokenStore(private val context: Context) {
    private object Keys {
        val ACCESS_TOKEN = stringPreferencesKey("access_token")
        val REFRESH_TOKEN = stringPreferencesKey("refresh_token")
        val USER_ID = stringPreferencesKey("user_id")
        val EMAIL = stringPreferencesKey("email")
        val DISPLAY_NAME = stringPreferencesKey("display_name")
    }

    val sessionFlow: Flow<AuthSession?> = context.authDataStore.data.map { prefs ->
        val access = prefs[Keys.ACCESS_TOKEN] ?: return@map null
        val refresh = prefs[Keys.REFRESH_TOKEN] ?: return@map null
        val userId = prefs[Keys.USER_ID] ?: return@map null
        AuthSession(
            accessToken = access,
            refreshToken = refresh,
            userId = userId,
            email = prefs[Keys.EMAIL].orEmpty(),
            displayName = prefs[Keys.DISPLAY_NAME].orEmpty()
        )
    }

    suspend fun current(): AuthSession? = sessionFlow.first()

    suspend fun saveSession(session: AuthSession) {
        context.authDataStore.edit {
            it[Keys.ACCESS_TOKEN] = session.accessToken
            it[Keys.REFRESH_TOKEN] = session.refreshToken
            it[Keys.USER_ID] = session.userId
            it[Keys.EMAIL] = session.email
            it[Keys.DISPLAY_NAME] = session.displayName
        }
    }

    suspend fun clear() {
        context.authDataStore.edit { it.clear() }
    }
}
