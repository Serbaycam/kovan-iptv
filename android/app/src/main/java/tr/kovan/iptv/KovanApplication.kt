package tr.kovan.iptv

import android.app.Application
import tr.kovan.iptv.data.db.KovanDatabase

class KovanApplication : Application() {
    lateinit var db: KovanDatabase
        private set

    override fun onCreate() {
        super.onCreate()
        db = KovanDatabase(this)
    }
}
