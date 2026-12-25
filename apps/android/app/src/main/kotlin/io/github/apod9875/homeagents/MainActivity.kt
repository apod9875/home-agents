package io.github.apod9875.homeagents

import android.app.Application
import android.content.Context
import android.os.Build
import android.os.Bundle
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import android.util.Base64
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import androidx.lifecycle.viewmodel.compose.viewModel
import io.github.apod9875.homeagents.ui.App
import io.github.apod9875.homeagents.ui.HomeAgentsTheme
import java.security.KeyStore
import java.security.MessageDigest
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec
import kotlinx.coroutines.launch

/** Credentials sealed with an Android Keystore key; other settings in plain preferences. */
private class Keep(context: Context) : Vault, Settings {
    private val prefs = context.getSharedPreferences("home-agents", Context.MODE_PRIVATE)

    override var server: String?
        get() = prefs.getString("server", null)
        set(value) = prefs.edit().apply { if (value == null) remove("server") else putString("server", value) }.apply()

    override suspend fun load(server: String): String? {
        val stored = prefs.getString(tokenKey(server), null) ?: return null
        return try {
            val bytes = Base64.decode(stored, Base64.NO_WRAP)
            val iv = bytes.copyOfRange(0, IV_SIZE)
            val body = bytes.copyOfRange(IV_SIZE, bytes.size)
            val cipher = Cipher.getInstance(TRANSFORM)
            cipher.init(Cipher.DECRYPT_MODE, key(), GCMParameterSpec(TAG_BITS, iv))
            String(cipher.doFinal(body), Charsets.UTF_8)
        } catch (_: Exception) {
            // A key the device can no longer unseal is the same as none: a new account is made.
            null
        }
    }

    override suspend fun save(token: String, server: String) {
        try {
            val cipher = Cipher.getInstance(TRANSFORM)
            cipher.init(Cipher.ENCRYPT_MODE, key())
            val body = cipher.doFinal(token.toByteArray(Charsets.UTF_8))
            val bytes = cipher.iv + body
            prefs.edit().putString(tokenKey(server), Base64.encodeToString(bytes, Base64.NO_WRAP)).apply()
        } catch (cause: Exception) {
            throw Failure("storage", "Couldn't save the credential on this device.").initCause(cause) as Failure
        }
    }

    private fun tokenKey(server: String): String {
        val hash = MessageDigest.getInstance("SHA-256").digest(server.toByteArray(Charsets.UTF_8))
        return "token:" + hash.joinToString("") { "%02x".format(it) }
    }

    private fun key(): SecretKey {
        val store = KeyStore.getInstance("AndroidKeyStore").apply { load(null) }
        (store.getEntry(ALIAS, null) as? KeyStore.SecretKeyEntry)?.let { return it.secretKey }
        val generator = KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, "AndroidKeyStore")
        generator.init(
            KeyGenParameterSpec.Builder(ALIAS, KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT)
                .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
                .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
                .build(),
        )
        return generator.generateKey()
    }

    private companion object {
        const val ALIAS = "home-agents"
        const val TRANSFORM = "AES/GCM/NoPadding"
        const val IV_SIZE = 12
        const val TAG_BITS = 128
    }
}

internal class AppModel(app: Application) : AndroidViewModel(app) {
    private val keep = Keep(app)
    val session: Session = Session(keep, keep, Build.MODEL ?: "Android", viewModelScope)

    init {
        viewModelScope.launch { session.open() }
    }
}

class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        setContent {
            HomeAgentsTheme {
                val model: AppModel = viewModel()
                App(model.session)
            }
        }
    }
}
