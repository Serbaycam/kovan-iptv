package tr.kovan.iptv.ui.screens

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Delete
import androidx.compose.material.icons.filled.Link
import androidx.compose.material.icons.filled.Visibility
import androidx.compose.material.icons.filled.VisibilityOff
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.OutlinedTextFieldDefaults
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.text.input.VisualTransformation
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import tr.kovan.iptv.data.model.Account
import tr.kovan.iptv.data.util.TextUtil
import tr.kovan.iptv.ui.components.ThinProgressBar
import tr.kovan.iptv.ui.components.rememberIsLandscape
import tr.kovan.iptv.ui.theme.AccentCyan
import tr.kovan.iptv.ui.theme.AccentRed
import tr.kovan.iptv.ui.theme.BgRoot
import tr.kovan.iptv.ui.theme.BgSidebar
import tr.kovan.iptv.ui.theme.BgSurface
import tr.kovan.iptv.ui.theme.BorderSubtle
import tr.kovan.iptv.ui.theme.TextMuted
import tr.kovan.iptv.ui.theme.TextPrimary
import tr.kovan.iptv.ui.theme.TextSecondary

@Composable
fun LoginScreen(
    savedAccounts: List<Account>,
    canCancel: Boolean,
    isBusy: Boolean,
    syncMessage: String,
    syncFraction: Float,
    errorMessage: String?,
    onSubmit: (profileName: String, serverUrl: String, username: String, password: String) -> Unit,
    onSwitchSaved: (Long) -> Unit,
    onDeleteSaved: (Long) -> Unit,
    onCancel: () -> Unit,
) {
    val isLandscape = rememberIsLandscape()
    var profileName by remember { mutableStateOf("IPTV Hesabım") }
    var serverUrl by remember { mutableStateOf("") }
    var username by remember { mutableStateOf("") }
    var password by remember { mutableStateOf("") }
    var showPassword by remember { mutableStateOf(false) }
    var showM3uHelper by remember { mutableStateOf(false) }
    var m3uInput by remember { mutableStateOf("") }
    var localInfo by remember { mutableStateOf<String?>(null) }
    var localError by remember { mutableStateOf<String?>(null) }

    val fieldColors = OutlinedTextFieldDefaults.colors(
        focusedBorderColor = AccentCyan,
        unfocusedBorderColor = BorderSubtle,
        focusedContainerColor = BgSurface,
        unfocusedContainerColor = BgSurface,
        focusedTextColor = TextPrimary,
        unfocusedTextColor = TextPrimary,
    )

    val loginFormCard: @Composable () -> Unit = {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .clip(RoundedCornerShape(16.dp))
                .background(BgSidebar)
                .border(1.dp, BorderSubtle, RoundedCornerShape(16.dp))
                .padding(16.dp),
        ) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text("Xtream API Girişi", color = TextPrimary, fontSize = 17.sp, fontWeight = FontWeight.Bold)
                if (canCancel) {
                    TextButton(onClick = onCancel) {
                        Text("Geri Dön", color = AccentCyan)
                    }
                }
            }
            Text(
                "Bilgileriniz telefonunuzda yerel saklanır; sonraki açılışlarda şifre sormadan otomatik giriş yapılır.",
                color = TextSecondary,
                fontSize = 12.sp,
                lineHeight = 16.sp,
            )
            Spacer(Modifier.height(10.dp))

            OutlinedButton(
                onClick = { showM3uHelper = !showM3uHelper },
                modifier = Modifier.fillMaxWidth(),
            ) {
                Icon(Icons.Default.Link, null, tint = AccentCyan, modifier = Modifier.size(18.dp))
                Spacer(Modifier.width(8.dp))
                Text("M3U Linkinden Otomatik Doldur", color = AccentCyan, fontSize = 13.sp)
            }

            if (showM3uHelper) {
                Spacer(Modifier.height(8.dp))
                OutlinedTextField(
                    value = m3uInput,
                    onValueChange = { m3uInput = it },
                    label = { Text("M3U / get.php bağlantısı", color = TextSecondary) },
                    placeholder = { Text("http://sunucu:8080/get.php?username=...&password=...", color = TextMuted) },
                    singleLine = true,
                    colors = fieldColors,
                    modifier = Modifier.fillMaxWidth(),
                )
                Spacer(Modifier.height(6.dp))
                Button(
                    onClick = {
                        val parsed = TextUtil.parseM3uCredentials(m3uInput)
                        if (parsed != null) {
                            serverUrl = parsed.serverUrl
                            username = parsed.username
                            password = parsed.password
                            localInfo = "M3U bağlantısından bilgiler otomatik dolduruldu."
                            localError = null
                        } else {
                            localError = "Geçerli Xtream M3U linki bulunamadı (username ve password gerekli)."
                        }
                    },
                    colors = ButtonDefaults.buttonColors(containerColor = BgSurface, contentColor = AccentCyan),
                ) {
                    Text("Linki Ayrıştır")
                }
            }

            Spacer(Modifier.height(10.dp))
            OutlinedTextField(
                value = profileName,
                onValueChange = { profileName = it },
                enabled = !isBusy,
                label = { Text("Profil Adı", color = TextSecondary) },
                singleLine = true,
                colors = fieldColors,
                modifier = Modifier.fillMaxWidth(),
            )
            Spacer(Modifier.height(8.dp))
            OutlinedTextField(
                value = serverUrl,
                onValueChange = { next ->
                    if (next.contains("username=") && next.contains("password=")) {
                        val parsed = TextUtil.parseM3uCredentials(next)
                        if (parsed != null) {
                            serverUrl = parsed.serverUrl
                            if (username.isBlank()) username = parsed.username
                            if (password.isBlank()) password = parsed.password
                            localInfo = "Yapıştırılan M3U adresinden giriş bilgileri ayrıştırıldı."
                            return@OutlinedTextField
                        }
                    }
                    serverUrl = next
                },
                enabled = !isBusy,
                label = { Text("Sunucu Adresi (URL)", color = TextSecondary) },
                placeholder = { Text("http://ornek-sunucu.com:8080", color = TextMuted) },
                singleLine = true,
                keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Uri),
                colors = fieldColors,
                modifier = Modifier.fillMaxWidth(),
            )
            Spacer(Modifier.height(8.dp))
            OutlinedTextField(
                value = username,
                onValueChange = { username = it },
                enabled = !isBusy,
                label = { Text("Kullanıcı Adı", color = TextSecondary) },
                singleLine = true,
                colors = fieldColors,
                modifier = Modifier.fillMaxWidth(),
            )
            Spacer(Modifier.height(8.dp))
            OutlinedTextField(
                value = password,
                onValueChange = { password = it },
                enabled = !isBusy,
                label = { Text("Şifre", color = TextSecondary) },
                singleLine = true,
                visualTransformation = if (showPassword) VisualTransformation.None else PasswordVisualTransformation(),
                trailingIcon = {
                    IconButton(onClick = { showPassword = !showPassword }) {
                        Icon(
                            imageVector = if (showPassword) Icons.Default.VisibilityOff else Icons.Default.Visibility,
                            contentDescription = "Şifre Göster/Gizle",
                            tint = TextSecondary,
                        )
                    }
                },
                colors = fieldColors,
                modifier = Modifier.fillMaxWidth(),
            )

            val errToShow = localError ?: errorMessage
            if (!errToShow.isNullOrBlank()) {
                Spacer(Modifier.height(10.dp))
                Text(
                    text = "⚠ $errToShow",
                    color = Color(0xFFFECACA),
                    fontSize = 12.5.sp,
                    modifier = Modifier
                        .fillMaxWidth()
                        .clip(RoundedCornerShape(8.dp))
                        .background(Color(0xFF451419))
                        .border(1.dp, AccentRed, RoundedCornerShape(8.dp))
                        .padding(10.dp),
                )
            }

            if (!localInfo.isNullOrBlank()) {
                Spacer(Modifier.height(8.dp))
                Text(
                    text = "ℹ $localInfo",
                    color = TextPrimary,
                    fontSize = 12.sp,
                    modifier = Modifier
                        .fillMaxWidth()
                        .clip(RoundedCornerShape(8.dp))
                        .background(Color(0xFF0C3646))
                        .border(1.dp, AccentCyan, RoundedCornerShape(8.dp))
                        .padding(10.dp),
                )
            }

            Spacer(Modifier.height(14.dp))
            if (isBusy) {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    CircularProgressIndicator(color = AccentCyan, modifier = Modifier.size(20.dp), strokeWidth = 2.dp)
                    Spacer(Modifier.width(10.dp))
                    Text(syncMessage.ifBlank { "Bağlanılıyor..." }, color = AccentCyan, fontSize = 13.sp)
                }
                Spacer(Modifier.height(8.dp))
                ThinProgressBar(ratio = syncFraction.coerceAtLeast(0.08f), modifier = Modifier.fillMaxWidth())
            } else {
                Button(
                    onClick = {
                        if (serverUrl.isBlank() || username.isBlank() || password.isBlank()) {
                            localError = "Lütfen Sunucu Adresi, Kullanıcı Adı ve Şifre alanlarını doldurun."
                        } else {
                            localError = null
                            localInfo = null
                            onSubmit(profileName, serverUrl, username, password)
                        }
                    },
                    colors = ButtonDefaults.buttonColors(containerColor = AccentCyan, contentColor = BgRoot),
                    shape = RoundedCornerShape(12.dp),
                    modifier = Modifier
                        .fillMaxWidth()
                        .height(46.dp),
                ) {
                    Text("Giriş Yap ve Hesabı Kaydet", fontWeight = FontWeight.Bold, fontSize = 14.5.sp)
                }
            }
        }
    }

    val savedAccountsCard: @Composable () -> Unit = {
        if (savedAccounts.isNotEmpty() && !isBusy) {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(16.dp))
                    .background(BgSidebar)
                    .border(1.dp, BorderSubtle, RoundedCornerShape(16.dp))
                    .padding(14.dp),
            ) {
                Text("Kayıtlı Hesaplarım", color = TextPrimary, fontSize = 15.sp, fontWeight = FontWeight.Bold)
                Spacer(Modifier.height(8.dp))
                for (acc in savedAccounts) {
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .clip(RoundedCornerShape(10.dp))
                            .background(BgSurface)
                            .clickable { onSwitchSaved(acc.id) }
                            .padding(10.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Column(modifier = Modifier.weight(1f)) {
                            Text(acc.name, color = TextPrimary, fontWeight = FontWeight.Bold, fontSize = 13.5.sp)
                            val exp = acc.expDate?.let { TextUtil.formatUnixDate(it) } ?: "Sınırsız"
                            Text(
                                "${acc.username} • Bitiş: $exp",
                                color = TextSecondary,
                                fontSize = 11.5.sp,
                            )
                        }
                        IconButton(onClick = { onDeleteSaved(acc.id) }, modifier = Modifier.size(34.dp)) {
                            Icon(Icons.Default.Delete, "Sil", tint = TextMuted, modifier = Modifier.size(19.dp))
                        }
                    }
                    Spacer(Modifier.height(6.dp))
                }
            }
        }
    }

    if (isLandscape) {
        Row(
            modifier = Modifier
                .fillMaxSize()
                .background(BgRoot)
                .windowInsetsPadding(WindowInsets.safeDrawing)
                .padding(horizontal = 18.dp, vertical = 12.dp),
            horizontalArrangement = Arrangement.spacedBy(16.dp),
        ) {
            Column(
                modifier = Modifier
                    .weight(0.42f)
                    .fillMaxHeight()
                    .verticalScroll(rememberScrollState()),
                verticalArrangement = Arrangement.Center,
            ) {
                Text("KOVAN IPTV", color = AccentCyan, fontSize = 28.sp, fontWeight = FontWeight.ExtraBold)
                Spacer(Modifier.height(4.dp))
                Text(
                    "Xtream Codes ile Canlı TV, Filmler ve Diziler",
                    color = TextSecondary,
                    fontSize = 13.sp,
                )
                Spacer(Modifier.height(16.dp))
                savedAccountsCard()
            }

            Column(
                modifier = Modifier
                    .weight(0.58f)
                    .fillMaxHeight()
                    .verticalScroll(rememberScrollState()),
            ) {
                loginFormCard()
            }
        }
    } else {
        Column(
            modifier = Modifier
                .fillMaxSize()
                .background(BgRoot)
                .windowInsetsPadding(WindowInsets.safeDrawing)
                .verticalScroll(rememberScrollState())
                .padding(18.dp),
            horizontalAlignment = Alignment.CenterHorizontally,
        ) {
            Spacer(Modifier.height(12.dp))
            Text("KOVAN IPTV", color = AccentCyan, fontSize = 30.sp, fontWeight = FontWeight.ExtraBold)
            Spacer(Modifier.height(4.dp))
            Text(
                "Xtream Codes ile Canlı TV, Filmler ve Diziler",
                color = TextSecondary,
                fontSize = 13.5.sp,
            )
            Spacer(Modifier.height(18.dp))
            loginFormCard()
            if (savedAccounts.isNotEmpty() && !isBusy) {
                Spacer(Modifier.height(16.dp))
                savedAccountsCard()
            }
            Spacer(Modifier.height(20.dp))
        }
    }
}
