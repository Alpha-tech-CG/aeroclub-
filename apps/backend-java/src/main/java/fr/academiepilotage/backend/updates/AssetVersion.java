package fr.academiepilotage.backend.updates;

import jakarta.persistence.Column;
import jakarta.persistence.Entity;
import jakarta.persistence.GeneratedValue;
import jakarta.persistence.GenerationType;
import jakarta.persistence.Id;
import jakarta.persistence.Index;
import jakarta.persistence.Table;

/**
 * Une version d'un asset téléchargeable. Les mises à jour sont différentielles :
 * le client envoie sa version courante, le serveur renvoie les lignes dont la
 * {@code version} est plus récente. Un même {@code path} a plusieurs lignes au
 * fil des versions ; {@code revoked} signale un asset à supprimer côté client.
 */
@Entity
@Table(name = "asset_version", indexes = @Index(name = "idx_asset_version_version", columnList = "version"))
public class AssetVersion {

    @Id
    @GeneratedValue(strategy = GenerationType.IDENTITY)
    private Long id;

    @Column(nullable = false, length = 255)
    private String path;

    @Column(name = "asset_type", nullable = false, length = 32)
    private String assetType;

    /** Version globale monotone (sert de curseur de mise à jour). */
    @Column(nullable = false)
    private Long version;

    @Column(length = 64)
    private String sha256;

    @Column(name = "size_bytes")
    private Long sizeBytes;

    @Column(length = 500)
    private String url;

    @Column(nullable = false)
    private boolean revoked = false;

    public Long getId() {
        return id;
    }

    public String getPath() {
        return path;
    }

    public void setPath(String path) {
        this.path = path;
    }

    public String getAssetType() {
        return assetType;
    }

    public void setAssetType(String assetType) {
        this.assetType = assetType;
    }

    public Long getVersion() {
        return version;
    }

    public void setVersion(Long version) {
        this.version = version;
    }

    public String getSha256() {
        return sha256;
    }

    public void setSha256(String sha256) {
        this.sha256 = sha256;
    }

    public Long getSizeBytes() {
        return sizeBytes;
    }

    public void setSizeBytes(Long sizeBytes) {
        this.sizeBytes = sizeBytes;
    }

    public String getUrl() {
        return url;
    }

    public void setUrl(String url) {
        this.url = url;
    }

    public boolean isRevoked() {
        return revoked;
    }

    public void setRevoked(boolean revoked) {
        this.revoked = revoked;
    }
}
