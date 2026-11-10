package fr.academiepilotage.backend.catalog;

import jakarta.persistence.Column;
import jakarta.persistence.Entity;
import jakarta.persistence.GeneratedValue;
import jakarta.persistence.GenerationType;
import jakarta.persistence.Id;
import jakarta.persistence.Table;

/** Avion proposé au catalogue (fiche descriptive, pas le modèle de vol). */
@Entity
@Table(name = "aircraft")
public class Aircraft {

    @Id
    @GeneratedValue(strategy = GenerationType.IDENTITY)
    private Long id;

    @Column(nullable = false, unique = true, length = 16)
    private String code;

    @Column(nullable = false, length = 80)
    private String name;

    @Column(length = 60)
    private String manufacturer;

    @Column(length = 16)
    private String category;

    @Column(name = "cruise_speed_kt")
    private Integer cruiseSpeedKt;

    @Column(name = "service_ceiling_ft")
    private Integer serviceCeilingFt;

    @Column(length = 500)
    private String description;

    public Long getId() {
        return id;
    }

    public String getCode() {
        return code;
    }

    public void setCode(String code) {
        this.code = code;
    }

    public String getName() {
        return name;
    }

    public void setName(String name) {
        this.name = name;
    }

    public String getManufacturer() {
        return manufacturer;
    }

    public void setManufacturer(String manufacturer) {
        this.manufacturer = manufacturer;
    }

    public String getCategory() {
        return category;
    }

    public void setCategory(String category) {
        this.category = category;
    }

    public Integer getCruiseSpeedKt() {
        return cruiseSpeedKt;
    }

    public void setCruiseSpeedKt(Integer cruiseSpeedKt) {
        this.cruiseSpeedKt = cruiseSpeedKt;
    }

    public Integer getServiceCeilingFt() {
        return serviceCeilingFt;
    }

    public void setServiceCeilingFt(Integer serviceCeilingFt) {
        this.serviceCeilingFt = serviceCeilingFt;
    }

    public String getDescription() {
        return description;
    }

    public void setDescription(String description) {
        this.description = description;
    }
}
