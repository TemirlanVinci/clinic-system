const API_URL = 'http://localhost:8080/api';

const state = {
    token: localStorage.getItem('clinic_token') || null,
    userRole: null,
    userId: null
};

// ==========================================
// --- 1. УМНЫЙ API КЛИЕНТ И РОУТЕР ---
// ==========================================
async function apiFetch(endpoint, options = {}) {
    const headers = { 'Content-Type': 'application/json' };
    if (state.token) headers['Authorization'] = `Bearer ${state.token}`;

    const response = await fetch(`${API_URL}${endpoint}`, { ...options, headers });
    const data = await response.json().catch(() => ({}));

    if (!response.ok) {
        if (response.status === 401) logout();
        throw new Error(data.error || 'Ошибка запроса');
    }
    return data;
}

function switchView(viewId) {
    document.querySelectorAll('.view').forEach(el => el.classList.add('hidden'));
    document.getElementById(viewId).classList.remove('hidden');
    
    const nav = document.getElementById('main-nav');
    if (viewId === 'view-auth' || viewId === 'view-register') {
        nav.classList.add('hidden');
    } else {
        nav.classList.remove('hidden');
    }
}

// ==========================================
// --- 2. УВЕДОМЛЕНИЯ (TOASTS) ---
// ==========================================
function showToast(message, type = 'success') {
    const container = document.getElementById('toast-container');
    if (!container) return; 
    
    const toast = document.createElement('div');
    toast.className = `toast ${type}`;
    toast.textContent = message;
    
    container.appendChild(toast);
    
    setTimeout(() => {
        toast.remove();
    }, 3000);
}

// ==========================================
// --- 3. ИНИЦИАЛИЗАЦИЯ (ВХОД И РОУТИНГ) ---
// ==========================================
async function init() {
    if (state.token) {
        try {
            const userData = await apiFetch('/me');
            state.userRole = userData.role;
            state.userId = userData.user_id;
            
            document.getElementById('nav-links').innerHTML = `<span class="badge">Роль: ${state.userRole.toUpperCase()}</span>`;
            
            if (state.userRole === 'admin') {
                switchView('view-admin');
                loadAdminData();
            } else if (state.userRole === 'doctor') {
                switchView('view-doctor');
                loadDoctorData();
            } else {
                switchView('view-patient');
                loadPatientData(); 
            }
        } catch (e) {
            logout();
        }
    } else {
        switchView('view-auth');
    }
}

// ==========================================
// --- 4. АВТОРИЗАЦИЯ И РЕГИСТРАЦИЯ ---
// ==========================================
function logout() {
    state.token = null;
    state.userRole = null;
    localStorage.removeItem('clinic_token');
    switchView('view-auth');
}
document.getElementById('logout-btn').addEventListener('click', logout);

document.getElementById('go-to-register').addEventListener('click', (e) => {
    e.preventDefault();
    switchView('view-register');
});
document.getElementById('go-to-login').addEventListener('click', (e) => {
    e.preventDefault();
    switchView('view-auth');
});

document.getElementById('auth-form').addEventListener('submit', async (e) => {
    e.preventDefault();
    const login = document.getElementById('auth-login').value;
    const password = document.getElementById('auth-pass').value;
    const errorDiv = document.getElementById('auth-error');
    errorDiv.textContent = 'Загрузка...';
    
    try {
        const response = await apiFetch('/auth/login', {
            method: 'POST', body: JSON.stringify({ login, password })
        });
        localStorage.setItem('clinic_token', response.token);
        state.token = response.token;
        errorDiv.textContent = '';
        init();
    } catch (error) {
        errorDiv.textContent = error.message;
    }
});

document.getElementById('register-form').addEventListener('submit', async (e) => {
    e.preventDefault();
    const login = document.getElementById('reg-login').value;
    const password = document.getElementById('reg-pass').value;
    const fullName = document.getElementById('reg-name').value;
    const phone = document.getElementById('reg-phone').value;
    const errorDiv = document.getElementById('reg-error');
    
    errorDiv.textContent = 'Создание аккаунта...';
    
    try {
        await apiFetch('/auth/register', {
            method: 'POST', body: JSON.stringify({ login, password, role: 'patient' })
        });
        const loginResponse = await apiFetch('/auth/login', {
            method: 'POST', body: JSON.stringify({ login, password })
        });
        localStorage.setItem('clinic_token', loginResponse.token);
        state.token = loginResponse.token;
        
        await apiFetch('/patients', {
            method: 'POST', body: JSON.stringify({ full_name: fullName, phone: phone })
        });

        errorDiv.textContent = '';
        init();
    } catch (error) {
        errorDiv.textContent = 'Ошибка: ' + error.message;
    }
});

// ==========================================
// --- 5. ФУНКЦИОНАЛ УПРАВЛЕНИЯ СТАТУСАМИ ---
// ==========================================
window.updateStatus = async function(appointmentId, newStatus) {
    console.log(`[ClinicOS] Запрос на изменение статуса для ${appointmentId} -> "${newStatus}"`);
    
    try {
        const response = await apiFetch(`/appointments/${appointmentId}/status`, {
            method: 'PATCH',
            body: JSON.stringify({ status: newStatus })
        });
        
        showToast('Статус успешно изменен', 'success');
        
        // Моментально перерисовываем интерфейс для роли, под которой сидим
        if (state.userRole === 'admin') loadAdminData();
        if (state.userRole === 'doctor') loadDoctorData();
        if (state.userRole === 'patient') loadPatientData();
    } catch (error) {
        console.error('[ClinicOS] Критическая ошибка выполнения PATCH:', error);
        showToast(error.message, 'error');
    }
}

// ==========================================
// --- 6. ФУНКЦИОНАЛ АДМИНА ---
// ==========================================
async function loadAdminData() {
    try {
        const appointments = await apiFetch('/appointments/all');
        const tbody = document.getElementById('admin-appointments-body');
        if (appointments.length === 0) {
            tbody.innerHTML = '<tr><td colspan="6" style="text-align:center; padding: 2rem;">Нет записей</td></tr>';
        } else {
            tbody.innerHTML = appointments.map(apt => {
                const patient = apt.patient_name || 'Не указан';
                const doctor = apt.doctor_name || 'Не указан';
                
                const currentStatus = apt.status ? apt.status.toLowerCase() : '';
                
                let actionsHtml = '';
                if (currentStatus === 'booked') {
                    actionsHtml = `
                        <button class="btn-outline" style="padding: 0.2rem 0.5rem; font-size: 0.8rem; border-color: #ef4444; color: #ef4444;" onclick="updateStatus('${apt.id}', 'cancelled')">Отменить</button>
                        <button class="btn-primary" style="padding: 0.2rem 0.5rem; font-size: 0.8rem; background: #10b981;" onclick="updateStatus('${apt.id}', 'completed')">Завершить</button>
                    `;
                }

                return `
                    <tr>
                        <td>${apt.appointment_date}</td>
                        <td>${apt.start_time.slice(0,5)} - ${apt.end_time.slice(0,5)}</td>
                        <td><strong>${patient}</strong></td>
                        <td>${doctor}</td>
                        <td><span class="badge status-${currentStatus}">${currentStatus.toUpperCase()}</span></td>
                        <td><div class="flex-gap">${actionsHtml}</div></td>
                    </tr>
                `;
            }).join('');
        }

        const doctors = await apiFetch('/doctors');
        const select = document.getElementById('sched-doctor');
        if (doctors.length === 0) {
            select.innerHTML = '<option value="">Нет доступных врачей</option>';
        } else {
            select.innerHTML = '<option value="">Выберите врача...</option>' + 
                doctors.map(d => `<option value="${d.id}">${d.full_name} (${d.specialty})</option>`).join('');
        }
    } catch (e) {
        showToast("Ошибка загрузки данных админа", "error");
    }
}

document.getElementById('form-create-doctor').addEventListener('submit', async (e) => {
    e.preventDefault();
    const btn = e.target.querySelector('button');
    btn.textContent = 'Создание...';
    
    try {
        const regResponse = await apiFetch('/auth/register', {
            method: 'POST',
            body: JSON.stringify({
                login: document.getElementById('doc-login').value,
                password: document.getElementById('doc-pass').value,
                role: 'doctor'
            })
        });
        
        await apiFetch('/doctors', {
            method: 'POST',
            body: JSON.stringify({
                user_id: regResponse.user_id,
                full_name: document.getElementById('doc-name').value,
                specialty: document.getElementById('doc-spec').value
            })
        });
        
        showToast('Профиль врача успешно создан!', 'success');
        e.target.reset();
        loadAdminData(); 
    } catch (error) {
        showToast(error.message, 'error');
    } finally {
        btn.textContent = 'Создать профиль';
    }
});

document.getElementById('form-create-schedule').addEventListener('submit', async (e) => {
    e.preventDefault();
    const btn = e.target.querySelector('button');
    btn.textContent = 'Сохранение...';
    
    try {
        const startTime = document.getElementById('sched-start').value + ':00';
        const endTime = document.getElementById('sched-end').value + ':00';
        
        const payload = {
            doctor_id: document.getElementById('sched-doctor').value,
            work_date: document.getElementById('sched-date').value,
            start_time: startTime,
            end_time: endTime
        };
        
        await apiFetch('/schedules', { method: 'POST', body: JSON.stringify(payload) });
        
        showToast('Смена успешно открыта!', 'success'); 
        e.target.reset();
    } catch (error) {
        showToast(error.message, 'error'); 
    } finally {
        btn.textContent = 'Сохранить график';
    }
});

// ==========================================
// --- 7. ФУНКЦИОНАЛ ПАЦИЕНТА ---
// ==========================================
async function loadPatientData() {
    try {
        const doctors = await apiFetch('/doctors');
        
        const doctorsMap = {};
        doctors.forEach(doc => {
            doctorsMap[doc.id] = { name: doc.full_name, specialty: doc.specialty };
        });

        const myAppointments = await apiFetch('/appointments'); 
        const today = new Date().toISOString().split('T')[0];
        
        // Предстоящие: только активные (booked) записи, назначенные на сегодня или будущее
        const upcoming = myAppointments.filter(apt => apt.status === 'booked' && apt.appointment_date >= today);
        
        // В историю идет всё завершенное, отмененное или то, что просрочено по дате
        const history = myAppointments.filter(apt => 
            apt.status === 'completed' || 
            apt.status === 'cancelled' || 
            apt.appointment_date < today
        );

        const myApptList = document.getElementById('my-appointments-list');
        const historyList = document.getElementById('history-appointments-list');

        const generateCard = (apt, isHistory = false) => {
            const docInfo = doctorsMap[apt.doctor_id] || { name: 'Специалист клиники', specialty: 'Врач' };
            const opacityStyle = isHistory ? 'opacity: 0.6; filter: grayscale(1);' : '';
            return `
                <div class="card" style="border-left: 4px solid var(--primary); margin-bottom: 1rem; ${opacityStyle}">
                    <div class="header-flex" style="margin-bottom: 0.5rem;">
                        <span class="badge status-${apt.status}">${apt.status.toUpperCase()}</span>
                        <span style="font-size: 0.85rem; color: var(--text-muted);">
                            <i class="ri-calendar-line"></i> ${apt.appointment_date}
                        </span>
                    </div>
                    <h4 style="margin: 0.5rem 0 0.25rem 0; font-size: 1.1rem; font-weight: 600;">
                        <i class="ri-user-heart-line" style="color: var(--primary);"></i> ${docInfo.name}
                    </h4>
                    <p class="subtitle" style="margin: 0 0 1rem 0; font-size: 0.85rem; color: var(--text-muted);">
                        ${docInfo.specialty}
                    </p>
                    <div style="font-size: 0.9rem; background: #f9fafb; padding: 0.5rem 0.75rem; border-radius: 0.25rem; border: 1px solid var(--border-color);">
                        <strong><i class="ri-time-line"></i> Время приема:</strong> 
                        <span style="color: var(--primary); font-weight: 500;">${apt.start_time.slice(0,5)} - ${apt.end_time.slice(0,5)}</span>
                    </div>
                </div>
            `;
        };
        
        if (upcoming.length === 0) {
            myApptList.innerHTML = '<p style="color: #6b7280; padding: 1rem 0;">У вас пока нет активных записей на прием.</p>';
        } else {
            myApptList.innerHTML = upcoming.map(apt => generateCard(apt)).join('');
        }

        if (historyList) {
            if (history.length === 0) {
                historyList.innerHTML = '<p style="color: #6b7280; padding: 1rem 0;">История посещений пуста.</p>';
            } else {
                historyList.innerHTML = history.map(apt => generateCard(apt, true)).join('');
            }
        }

        const doctorsList = document.getElementById('doctors-list');
        const renderDoctors = (docsToRender) => {
            if (docsToRender.length === 0) {
                doctorsList.innerHTML = '<p style="color: #6b7280; padding: 1rem 0;">Врачи не найдены.</p>';
                return;
            }
            doctorsList.innerHTML = docsToRender.map(doc => `
                <div class="card" style="display: flex; flex-direction: column; justify-content: space-between;">
                    <div>
                        <h3 style="margin: 0 0 0.5rem 0; font-size: 1.15rem;"><i class="ri-user-md-line"></i> ${doc.full_name}</h3>
                        <p class="subtitle" style="margin-bottom: 1.5rem;">${doc.specialty}</p>
                    </div>
                    <button class="btn-outline w-full" onclick="openBookingModal('${doc.id}', '${doc.full_name}')">
                        Выбрать время
                    </button>
                </div>
            `).join('');
        };

        renderDoctors(doctors);

        const searchInput = document.getElementById('doctor-search');
        if (searchInput) {
            searchInput.oninput = (e) => {
                const query = e.target.value.toLowerCase();
                const filtered = doctors.filter(d => 
                    d.full_name.toLowerCase().includes(query) || 
                    d.specialty.toLowerCase().includes(query)
                );
                renderDoctors(filtered);
            };
        }

    } catch (error) {
        showToast('Ошибка обновления панели данных', 'error');
    }
}

// ==========================================
// --- 8. ФУНКЦИОНАЛ ВРАЧА (ФИО, ТЕЛЕФОН И СТАТУСЫ) ---
// ==========================================
async function loadDoctorData() {
    try {
        const profile = await apiFetch('/doctors/me');
        const docInfoElement = document.getElementById('doc-profile-info');
        
        if (profile && profile.full_name) {
            docInfoElement.innerHTML = `<i class="ri-stethoscope-line"></i> ${profile.full_name} | ${profile.specialty}`;
        }

        const appointments = await apiFetch('/appointments/doctor');
        const list = document.getElementById('doctor-appointments-list');

        if (appointments.length === 0) {
            list.innerHTML = '<p style="color: var(--text-muted); padding: 1rem 0;">На сегодня записей нет. Вы можете отдыхать.</p>';
        } else {
            list.innerHTML = appointments.map(apt => {
                const patientName = apt.patient_name || 'Неизвестный пациент';
                const patientPhone = apt.patient_phone || 'Телефон не указан';
                
                const currentStatus = apt.status ? apt.status.toLowerCase() : '';
                
                let actionsHtml = '';
                if (currentStatus === 'booked') {
                    actionsHtml = `
                        <div class="flex-gap" style="margin-top: 1rem;">
                            <button class="btn-outline" style="flex: 1; padding: 0.5rem; font-size: 0.9rem; border-color: #ef4444; color: #ef4444;" onclick="updateStatus('${apt.id}', 'cancelled')">Отменить прием</button>
                            <button class="btn-primary" style="flex: 1; padding: 0.5rem; font-size: 0.9rem; background: #10b981;" onclick="updateStatus('${apt.id}', 'completed')">Прием завершен</button>
                        </div>
                    `;
                }

                return `
                    <div class="card" style="border-left: 4px solid var(--primary); margin-bottom: 1rem;">
                        <div class="header-flex" style="margin-bottom: 0.5rem;">
                            <span class="badge status-${currentStatus}">${currentStatus.toUpperCase()}</span>
                            <span style="font-size: 0.85rem; color: var(--text-muted);">
                                <i class="ri-calendar-line"></i> ${apt.appointment_date}
                            </span>
                        </div>
                        <h4 style="margin: 0.5rem 0 0.25rem 0; font-size: 1.2rem; font-weight: 600;">
                            <i class="ri-user-line" style="color: var(--primary);"></i> ${patientName}
                        </h4>
                        <p style="margin: 0 0 1rem 0; font-size: 0.9rem; color: var(--text-muted);">
                            <i class="ri-phone-line"></i> ${patientPhone}
                        </p>
                        <div style="font-size: 0.9rem; background: #f9fafb; padding: 0.5rem 0.75rem; border-radius: 0.25rem; border: 1px solid var(--border-color);">
                            <strong><i class="ri-time-line"></i> Время:</strong> ${apt.start_time.slice(0,5)} - ${apt.end_time.slice(0,5)}
                        </div>
                        ${actionsHtml}
                    </div>
                `;
            }).join('');
        }
    } catch (error) {
        showToast('Ошибка загрузки панели врача', 'error');
    }
}

// ==========================================
// --- 9. ЗАПИСЬ НА ПРИЕМ (СЕТКА СЛОТОВ) ---
// ==========================================
const modal = document.getElementById('booking-modal');
if(modal) {
    document.getElementById('close-modal').addEventListener('click', () => modal.classList.add('hidden'));
}

function generateTimeSlots(startStr, endStr) {
    const slots = [];
    const [startH, startM] = startStr.split(':').map(Number);
    const [endH, endM] = endStr.split(':').map(Number);
    
    let current = new Date(0, 0, 0, startH, startM);
    const end = new Date(0, 0, 0, endH, endM);
    
    while (current < end) {
        slots.push(current.toTimeString().slice(0, 5));
        current.setMinutes(current.getMinutes() + 30);
    }
    return slots;
}

window.openBookingModal = async function(doctorId, doctorName) {
    document.getElementById('modal-doc-name').textContent = `Запись: ${doctorName}`;
    const scheduleContainer = document.getElementById('modal-schedules');
    scheduleContainer.innerHTML = '<p>Загрузка расписания...</p>';
    modal.classList.remove('hidden');

    try {
        const schedules = await apiFetch(`/schedules/${doctorId}`);
        
        if (schedules.length === 0) {
            scheduleContainer.innerHTML = '<p style="color: var(--text-muted);">У врача пока нет открытых смен.</p>';
            return;
        }

        scheduleContainer.innerHTML = schedules.map(sch => {
            const slots = generateTimeSlots(sch.start_time, sch.end_time);
            
            const slotsHtml = slots.map(time => `
                <button class="slot-btn" onclick="bookAppointment('${doctorId}', '${sch.work_date}', '${time}')">
                    ${time}
                </button>
            `).join('');

            return `
                <div style="margin-bottom: 2rem;">
                    <div style="border-bottom: 1px solid var(--border-color); padding-bottom: 0.5rem;">
                        <strong><i class="ri-calendar-event-line" style="color: var(--primary);"></i> ${sch.work_date}</strong>
                        <span style="font-size: 0.85rem; color: var(--text-muted); margin-left: 10px;">
                            Смена: ${sch.start_time.slice(0,5)} - ${sch.end_time.slice(0,5)}
                        </span>
                    </div>
                    <div class="slots-grid">
                        ${slotsHtml}
                    </div>
                </div>
            `;
        }).join('');
    } catch (e) {
        scheduleContainer.innerHTML = '<p class="error">Ошибка загрузки расписания</p>';
    }
}

window.bookAppointment = async function(doctorId, date, timeStr) {
    const startTime = timeStr + ':00';
    const [hours, minutes] = timeStr.split(':').map(Number);
    const endDate = new Date(0, 0, 0, hours, minutes + 30);
    const endStr = endDate.toTimeString().slice(0, 8);

    try {
        document.getElementById('modal-schedules').innerHTML = '<p>Бронируем слот...</p>';
        
        await apiFetch('/appointments', {
            method: 'POST',
            body: JSON.stringify({
                doctor_id: doctorId,
                appointment_date: date,
                start_time: startTime,
                end_time: endStr
            })
        });

        showToast('Вы успешно записаны!', 'success');
        modal.classList.add('hidden');
        loadPatientData(); 
    } catch (error) {
        showToast(error.message, 'error');
        modal.classList.add('hidden');
    }
}

init();